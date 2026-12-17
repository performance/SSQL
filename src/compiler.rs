//! SSQL Compiler
//!
//! Orchestrates the full compilation pipeline:
//! 1. Discover and load schema from a sibling native DDL file (`schema.सं`)
//! 2. Lex source into tokens
//! 3. Pass 1: Build symbol table
//! 4. Pass 2: Annotate tokens with Vibhakti
//! 5. Parse into AST (chumsky-based, see `ssql_parser/`)
//! 6. Semantic analysis with type checking
//! 7. CodeGen via dialect adaptor

use std::collections::HashMap;
use std::path::Path;
use std::fs;
use anyhow::{Context, Result, bail};

use crate::schema::Schema;
use crate::codegen::traits::{SqlDialectAdaptor, TableRef, ColumnRef};
use crate::codegen::sqlite::SQLiteAdaptor;
use crate::codegen::postgres::PostgresAdaptor;

/// Reorders CREATE TABLE statements (only - views, functions, and every
/// other statement type keep their original position) so that a table is
/// never emitted before a table it has a foreign key to, using the
/// already-fully-populated `schema` (built in an earlier pass, see
/// `update_from_ddl`) to resolve each FK's target to a physical table name.
/// DDL statement order in the source .सं file has no guaranteed relationship
/// to dependency order (for example,
/// examples/university_bookstore/SAMSQL/schema.सं declares "sales"
/// before "stores" despite a FK from the former to the latter, which is
/// fatal on Postgres: it validates FK targets exist at CREATE TABLE time).
/// Falls back to leaving the original order untouched if a cycle is
/// detected (a genuine circular FK, which no reordering can fix) or if a
/// dependency points outside this batch (nothing to reorder against).
fn topo_sort_table_creates(statements: Vec<crate::ast::Statement>, schema: &Schema) -> Vec<crate::ast::Statement> {
    use std::collections::{HashMap, HashSet};

    let mut indices = Vec::new();
    let mut phys_names = Vec::new();
    let mut deps_per: Vec<HashSet<String>> = Vec::new();

    for (i, stmt) in statements.iter().enumerate() {
        if let crate::ast::Statement::Ddl(crate::ast::DdlStatement::Create(cs)) = stmt {
            let pratipadika = cs.type_name.pratipadika.as_str();
            let is_table = !matches!(
                pratipadika,
                "दृश्यम्" | "दृश्य" | "कल्पितपटल" | "कल्पितपटलम्"
            );
            if !is_table {
                continue;
            }
            let phys = cs.sql_name.clone().unwrap_or_else(|| cs.name.pratipadika.clone());
            let mut deps = HashSet::new();
            for col in &cs.columns {
                for c in &col.constraints {
                    if let crate::ast::Constraint::ForeignKey(ident) = c {
                        let target = schema.resolve_table(&ident.text)
                            .or_else(|| schema.resolve_table(&ident.pratipadika))
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| ident.pratipadika.clone());
                        if target != phys {
                            deps.insert(target);
                        }
                    }
                }
            }
            indices.push(i);
            phys_names.push(phys);
            deps_per.push(deps);
        }
    }

    if indices.len() <= 1 {
        return statements;
    }

    let name_to_pos: HashMap<&str, usize> = phys_names.iter().enumerate()
        .map(|(pos, n)| (n.as_str(), pos))
        .collect();

    let n = indices.len();
    let mut in_degree = vec![0usize; n];
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (pos, deps) in deps_per.iter().enumerate() {
        for dep_name in deps {
            if let Some(&dep_pos) = name_to_pos.get(dep_name.as_str()) {
                if dep_pos != pos {
                    adj[dep_pos].push(pos);
                    in_degree[pos] += 1;
                }
            }
        }
    }

    // Kahn's algorithm; the ready-set is re-sorted each iteration so ties
    // resolve in original-index order rather than arbitrary HashSet order,
    // keeping the result deterministic and as close to source order as the
    // dependency constraints allow.
    let mut ready: Vec<usize> = (0..n).filter(|&i| in_degree[i] == 0).collect();
    let mut sorted_order = Vec::with_capacity(n);
    while !ready.is_empty() {
        ready.sort();
        let cur = ready.remove(0);
        sorted_order.push(cur);
        for &next in &adj[cur] {
            in_degree[next] -= 1;
            if in_degree[next] == 0 {
                ready.push(next);
            }
        }
    }

    if sorted_order.len() != n {
        // Cycle detected - can't topologically sort, leave as authored.
        return statements;
    }

    let mut slots: Vec<Option<crate::ast::Statement>> = statements.into_iter().map(Some).collect();
    let mut table_stmts: Vec<Option<crate::ast::Statement>> = indices.iter().map(|&i| slots[i].take()).collect();
    for (k, &idx) in indices.iter().enumerate() {
        let source_pos = sorted_order[k];
        slots[idx] = table_stmts[source_pos].take();
    }

    // Hoist CREATE VIEW / CREATE INDEX statements to always emit after all
    // CREATE TABLEs. Table statements above keep their
    // original slot *positions* even after being reordered by FK
    // dependency - only their *content* moves between slots - so a
    // VIEW/INDEX originally sitting between a table's old and new position
    // could otherwise still end up emitted before a table it depends on.
    let last_table_idx = *indices.iter().max().unwrap();
    let mut hoisted: Vec<crate::ast::Statement> = Vec::new();
    for slot in slots.iter_mut() {
        let is_hoistable = match slot {
            Some(crate::ast::Statement::Ddl(crate::ast::DdlStatement::CreateIndex(_))) => true,
            Some(crate::ast::Statement::Ddl(crate::ast::DdlStatement::Create(cs))) => {
                matches!(cs.type_name.pratipadika.as_str(), "दृश्यम्" | "दृश्य")
            }
            _ => false,
        };
        if is_hoistable {
            hoisted.push(slot.take().unwrap());
        }
    }
    let mut result: Vec<crate::ast::Statement> = Vec::with_capacity(slots.len() + hoisted.len());
    for (i, slot) in slots.into_iter().enumerate() {
        if let Some(stmt) = slot {
            result.push(stmt);
        }
        if i == last_table_idx {
            result.append(&mut hoisted);
        }
    }
    result
}

/// Disambiguates un-aliased `SELECT` columns that immediately precede a
/// positional `प्रदाय` UDF call (`col1 च arg1 च arg2 च प्रदाय my_udf`):
/// because both the `SELECT` column list and positional `प्रदाय` arguments
/// are separated by `च`, the parser's `multi_positional_pradaya_tail` collects
/// all leading `च`-separated expressions into `FunctionCall.args`. When the
/// target UDF has a known parameter count `p` (`p >= 1`) and `args.len() > p`,
/// the leading `args.len() - p` expressions are the preceding bare `SELECT`
/// columns (`SelectItem { expr, alias: None, alias_decl: None }`) and the trailing `p`
/// expressions are the UDF's positional arguments.
fn normalize_udf_select_columns(ast: &mut crate::ast::AstNode, schema: &Schema) {
    use std::collections::HashMap;
    let mut arity_map: HashMap<String, usize> = schema
        .udf_params
        .iter()
        .map(|(k, v)| (k.clone(), v.len()))
        .collect();

    let stmts: &mut [crate::ast::Statement] = match ast {
        crate::ast::AstNode::QueryBatch { statements, .. } => statements.as_mut_slice(),
        crate::ast::AstNode::Statement(s) => std::slice::from_mut(s),
    };

    for stmt in stmts.iter() {
        if let crate::ast::Statement::Ddl(crate::ast::DdlStatement::CreateUdf(f)) = stmt {
            let p = f.params.len();
            let stem = f
                .name
                .pratipadika
                .trim_end_matches("म्")
                .trim_end_matches('ः')
                .to_string();
            arity_map.insert(f.name.text.clone(), p);
            arity_map.insert(f.name.pratipadika.clone(), p);
            arity_map.insert(stem, p);
        }
    }

    if arity_map.is_empty() {
        return;
    }

    fn normalize_dql(dql: &mut crate::ast::DqlStatement, arity_map: &HashMap<String, usize>) {
        let old_cols = std::mem::take(&mut dql.select.columns);
        let mut new_cols = Vec::with_capacity(old_cols.len());
        for col in old_cols {
            if let crate::ast::Expression::FunctionCall {
                ref name,
                ref args,
                ref window,
                ref pronoun_token,
            } = col.expr
            {
                let has_named = args.iter().any(|a| matches!(a, crate::ast::Expression::NamedArg { .. }));
                let clean = name
                    .trim_end_matches("म्")
                    .trim_end_matches('ः');
                let expected = arity_map
                    .get(name.as_str())
                    .or_else(|| arity_map.get(clean))
                    .copied();
                if !has_named {
                    if let Some(p) = expected {
                        if p >= 1 && args.len() > p {
                            let split_idx = args.len() - p;
                            for leading in &args[..split_idx] {
                                new_cols.push(crate::ast::SelectItem {
                                    expr: leading.clone(),
                                    alias: None, alias_decl: None,
                                });
                            }
                            new_cols.push(crate::ast::SelectItem {
                                expr: crate::ast::Expression::FunctionCall {
                                    name: name.clone(),
                                    args: args[split_idx..].to_vec(),
                                    window: window.clone(),
                                    pronoun_token: pronoun_token.clone(),
                                },
                                alias: col.alias,
                                alias_decl: col.alias_decl,
                            });
                            continue;
                        }
                    }
                }
            }
            new_cols.push(col);
        }
        dql.select.columns = new_cols;
    }

    for stmt in stmts.iter_mut() {
        match stmt {
            crate::ast::Statement::Dql(dql) => normalize_dql(dql, &arity_map),
            crate::ast::Statement::VarDecl { value, .. } => {
                if let crate::ast::Expression::Subquery(dql) = value.as_mut() {
                    normalize_dql(dql, &arity_map);
                }
            }
            _ => {}
        }
    }
}

/// Compiler configuration
pub struct CompilerConfig {
    pub dialect: String,
    pub verbose: bool,
    pub dump_ast: bool,
    pub dump_resolved: bool,
    pub dump_symtable: bool,
}

impl Default for CompilerConfig {
    fn default() -> Self {
        Self {
            dialect: "sqlite".to_string(),
            verbose: false,
            dump_ast: false,
            dump_resolved: false,
            dump_symtable: false,
        }
    }
}

/// The type an external value is bound as, from what its uses in one
/// statement meet. A value that meets columns of different kinds (text and
/// number, say) has no one type, and one that meets nothing has none at all:
/// PostgreSQL cannot prepare either, so both are errors on every dialect.
fn external_value_type(name: &str, contexts: &[crate::ast_codegen::ParamContext]) -> Result<Option<String>> {
    use crate::ast_codegen::ParamContext;
    if contexts.is_empty() {
        return Err(crate::diagnostics::Diagnostic::ExternalValueWithoutType { name: name.to_string() }.into());
    }
    let typed: Vec<(&'static str, &String)> = contexts.iter().filter_map(|c| match c {
        ParamContext::Typed { category, sql_type } => Some((*category, sql_type)),
        ParamContext::Untyped => None,
    }).collect();
    if let Some((first_kind, _)) = typed.first() {
        if let Some((kind, _)) = typed.iter().find(|(k, _)| k != first_kind) {
            return Err(crate::diagnostics::Diagnostic::ExternalValueTwoTypes { name: name.to_string(), first: *first_kind, second: *kind }.into());
        }
    }
    Ok(typed.first().map(|(_, sql_type)| (*sql_type).clone()))
}

/// The SSQL compiler
pub struct Compiler {
    pub schema: Schema,
    adaptor: Box<dyn SqlDialectAdaptor>,
    config: CompilerConfig,
    alias_counter: usize,
    /// The dumps the `dump_*` flags asked for, in order, for the caller to
    /// show; the library itself prints nothing.
    pub dumps: Vec<String>,
    /// For each SQL statement of the last compilation, in order, the
    /// external values it binds, in binding order (`?1`/`$1` first). Empty
    /// for a statement that binds none.
    pub statement_parameters: Vec<Vec<StatementParameter>>,
}

/// An external value a compiled SQL statement binds: its declared name and,
/// when a column gives it one, that column's SQL type.
#[derive(Clone, Debug, PartialEq)]
pub struct StatementParameter {
    pub name: String,
    pub sql_type: Option<String>,
}

impl Compiler {
    /// Create a new compiler
    pub fn new(config: CompilerConfig) -> Result<Self> {
        let adaptor: Box<dyn SqlDialectAdaptor> = match config.dialect.as_str() {
            "postgres" | "postgresql" => Box::new(PostgresAdaptor::new()),
            _ => Box::new(SQLiteAdaptor::new()),
        };
        
        Ok(Self {
            schema: Schema::default(),
            adaptor,
            config,
            alias_counter: 0,
            dumps: Vec::new(),
            statement_parameters: Vec::new(),
        })
    }
    
    /// Generate a unique table alias
    pub fn next_alias(&mut self) -> String {
        self.alias_counter += 1;
        format!("t{}", self.alias_counter)
    }
    
    /// Resolve a Sanskrit table name to SQL with auto-aliasing
    pub fn resolve_table(&mut self, sanskrit: &str) -> Option<TableRef> {
        // Get the SQL name first (immutable borrow ends here)
        let sql_name = self.schema.resolve_table(sanskrit)?.to_string();
        // Now we can mutate self
        let alias = self.next_alias();
        Some(TableRef {
            table_name: sql_name,
            alias,
        })
    }
    
    /// Resolve a Sanskrit column name to SQL
    pub fn resolve_column(&self, sanskrit: &str, table_context: Option<&str>) -> Option<ColumnRef> {
        self.schema.resolve_column(sanskrit, table_context).map(|(sql_name, sql_type, _)| {
            ColumnRef {
                table_alias: None, // Will be set by caller
                column_name: sql_name.to_string(),
                sql_type: Some(self.parse_sql_type(sql_type)),
            }
        })
    }
    
    /// Parse SQL type string to enum
    fn parse_sql_type(&self, type_str: &str) -> crate::ast::SqlType {
        match type_str {
            "integer" => crate::ast::SqlType::Integer,
            "real" => crate::ast::SqlType::Real,
            "numeric" => crate::ast::SqlType::Numeric,
            "text" => crate::ast::SqlType::Text,
            "date" => crate::ast::SqlType::Date,
            "timestamp" => crate::ast::SqlType::Timestamp,
            "boolean" => crate::ast::SqlType::Boolean,
            "blob" => crate::ast::SqlType::Blob,
            _ => crate::ast::SqlType::Text,
        }
    }
    
    /// Check if a column is safe for numeric aggregation
    pub fn is_numeric(&self, sanskrit_col: &str, table_context: Option<&str>) -> bool {
        self.schema.is_numeric_column(sanskrit_col, table_context)
    }
    
    /// Get the adaptor for SQL generation
    pub fn adaptor(&self) -> &dyn SqlDialectAdaptor {
        self.adaptor.as_ref()
    }
    
    /// Compile SSQL source to SQL
    pub fn compile(&mut self, source_path: &Path) -> Result<String> {
        let source = fs::read_to_string(source_path)
            .with_context(|| format!("Failed to read source file {:?}", source_path))?;
        
        // Auto-load native schema.सं from this file's directory or a parent
        // directory. Native SSQL DDL (schema.सं) is the authoritative
        // schema-declaration format across projects; if no schema.सं is
        // present in the directory hierarchy, compilation proceeds with
        // only in-file DDL declarations.
        let mut parent = source_path.parent();
        while let Some(p) = parent {
            let native_schema_path = p.join("schema.सं");

            let is_self_schema = if let (Ok(p1), Ok(p2)) = (native_schema_path.canonicalize(), source_path.canonicalize()) {
                p1 == p2
            } else {
                false
            };
            if native_schema_path.exists() && !is_self_schema {
                // A schema.सं was found - this directory is unambiguously the
                // intended schema root. Failing to load it from here on is a
                // hard error, not a cue to keep walking up to an unrelated
                // parent's schema: a stale/broken schema file must never be
                // silently skipped in favor of whatever schema happens to
                // exist further up the tree.
                let schema_source = fs::read_to_string(&native_schema_path)
                    .with_context(|| format!("Found schema file `{}` but failed to read it", native_schema_path.display()))?;
                self.load_schema_from_ssql_string(&schema_source)
                    .with_context(|| format!("Found schema file `{}` but failed to parse it - refusing to fall back to a parent directory's unrelated schema", native_schema_path.display()))?;
                break;
            }
            parent = p.parent();
        }

        self.compile_string_with_path(&source, source_path)
    }

    /// Load schema details dynamically from a SSQL DDL string
    /// Every table, column and CTE declaration names the nominative of its
    /// declared stem, gender and number (expert review J6/K2). The corpus
    /// ratchet held this until no finding was left; it is now an error. Only
    /// a source that declares something (each declaration names a gender) is
    /// checked, since the check parses it again.
    fn check_declarations(source: &str) -> Result<()> {
        if !["पुंलिङ्गम्", "स्त्रीलिङ्गम्", "नपुंसकलिङ्गम्"].iter().any(|g| source.contains(g)) {
            return Ok(());
        }
        if let Some(f) = crate::declaration_check::check_declarations(source).into_iter().next() {
            anyhow::bail!("Grammar error: `{}`: {}", f.name, f.problem);
        }
        Ok(())
    }

    /// A view's columns are those of its query, registered as a CTE's are, so
    /// a later statement can read from it (`अधिकविक्रीतपुस्तकेभ्यः
    /// विक्रीतप्रतिसङ्ख्या आह्रियताम्`); before, only a column that happened to share
    /// a name with its base table's resolved. The view keeps its physical name.
    fn register_views(&mut self, ddl_stmts: &[crate::ast::DdlStatement]) -> Result<()> {
        for ddl in ddl_stmts {
            let crate::ast::DdlStatement::Create(create) = ddl else { continue };
            let Some(query) = &create.query else { continue };
            let crate::ast::Statement::Dql(dql) = query.as_ref() else { continue };
            let mut name = create.name.clone();
            name.pratipadika = create.pratipadika.clone();
            name.vibhakti_form.linga = Some(create.gender);
            let source = dql.source.table.pratipadika.as_str();
            let joined: Vec<String> = dql.joins.iter().map(|j| j.table.pratipadika.clone()).collect();
            self.schema.register_cte(&name, &dql.select.columns, Some(source), &joined)?;
            let physical = create.sql_name.clone().unwrap_or_else(|| create.name.text.clone());
            if let Some(view) = self.schema.tables.get_mut(&create.pratipadika) {
                view.sql_name = physical;
            }
        }
        Ok(())
    }

    pub fn load_schema_from_ssql_string(&mut self, source: &str) -> Result<()> {
        Self::check_declarations(source)?;
        use crate::lexer::tokenize;
        use crate::ssql_parser::{convert_vibhakti_tokens, parse};
        
        let lexer_tokens = tokenize(source).context("Syntax error in the schema")?;
        let positions: Vec<usize> = lexer_tokens.iter().map(|t| t.position).collect();
        
        let mut annotator = crate::annotator::Annotator::new()?;
        let enriched_tokens = annotator.annotate(lexer_tokens, &self.schema)?;
        drop(annotator);
        let parser_tokens = convert_vibhakti_tokens(enriched_tokens);
        
        let ast = parse(parser_tokens).map_err(|errors| {
            crate::declaration_check::keyword_used_as_name(source)
                .map(|m| anyhow::anyhow!("Syntax error in the schema: {}", offsets_to_line_col(&m, source)))
                .unwrap_or_else(|| anyhow::anyhow!("Syntax error in the schema: {}", spans_to_offsets(&errors.join("; "), &positions, source.len())))
        })?;
        
        let mut ddl_stmts = Vec::new();
        match ast {
            crate::ast::AstNode::QueryBatch { statements, .. } => {
                for stmt in statements {
                    if let crate::ast::Statement::Ddl(ddl) = stmt {
                        ddl_stmts.push(ddl);
                    }
                }
            },
            crate::ast::AstNode::Statement(stmt) => {
                if let crate::ast::Statement::Ddl(ddl) = stmt {
                    ddl_stmts.push(ddl);
                }
            }
        }
        
        if !ddl_stmts.is_empty() {
            self.schema.update_from_ddl(&ddl_stmts, &self.config.dialect)?;
            self.register_views(&ddl_stmts)?;
        }
        
        Ok(())
    }

    /// Compile string helper that also handles artifact dumping if path is provided
    /// Compile `source`. When it fails, the error also names each word that
    /// would be an SSQL word with a final virāma (`शीर्षकम` → `शीर्षकम्`), as a
    /// hint (internal issue 0002); a source that compiles is never touched.
    pub fn compile_string_with_path(&mut self, source: &str, source_path: &Path) -> Result<String> {
        self.compile_string_with_path_unhinted(source, source_path).map_err(|e| {
            // A finding worded in `diagnostics` is labelled by its own kind,
            // not by the stage that met it ("Code generation failed").
            let e = match e.chain().find_map(|c| c.downcast_ref::<crate::diagnostics::Diagnostic>()) {
                Some(d) => anyhow::anyhow!("{}: {}", d.headline(), d),
                None => e,
            };
            // A message from a later stage (code generation) may still place a
            // word by its tokens (` at a..b`); every front end reads a byte offset.
            let e = match crate::lexer::tokenize(source) {
                Ok(tokens) => {
                    let text = format!("{:#}", e);
                    let positions: Vec<usize> = tokens.iter().map(|t| t.position).collect();
                    let located = spans_to_offsets(&text, &positions, source.len());
                    if located != text { anyhow::anyhow!("{}", located) } else { e }
                }
                Err(_) => e,
            };
            let hints: Vec<String> = self
                .missing_virama_suggestions(source)
                .into_iter()
                .map(|s| {
                    format!(
                        "Hint: `{}` at byte offset {} is not an SSQL word here, but `{}` is; did you mean `{}`, with a virāma?",
                        s.typed, s.start, s.suggested, s.suggested
                    )
                })
                .collect();
            if hints.is_empty() {
                e
            } else {
                anyhow::anyhow!("{:#}\n{}", e, hints.join("\n"))
            }
        })
    }

    /// Words of `source` that end in a consonant with its inherent अ, are
    /// not an SSQL word as written, and are one with a final virāma: a
    /// keyword or built-in name, a form of a table or column in the schema,
    /// or a name the source declares (`… इति आख्या`, `… इति बाह्या सञ्ज्ञा`).
    /// `पूरक` gets no suggestion, since `पूरक्` is not an SSQL word. Quoted
    /// text is never looked at.
    pub fn missing_virama_suggestions(&self, source: &str) -> Vec<ViramaSuggestion> {
        use crate::annotator::TokenType;
        let Ok(tokens) = crate::lexer::tokenize(source) else { return Vec::new() };
        let vocabulary: std::collections::HashSet<&str> = crate::vocabulary().into_iter().collect();
        let declared: std::collections::HashSet<&str> = tokens
            .windows(3)
            .filter(|w| {
                w[1].text == "इति"
                    && (w[2].text == "आख्या" || w[2].text == "बाह्या")
                    && matches!(w[0].token_type, TokenType::Identifier)
            })
            .map(|w| w[0].text.as_str())
            .collect();
        let known = |word: &str| {
            vocabulary.contains(word) || declared.contains(word) || self.schema.resolve_pratipadika(word).is_some()
        };
        let ends_in_inherent_a = |word: &str| word.chars().last().is_some_and(|c| ('\u{0915}'..='\u{0939}').contains(&c));
        let mut seen = std::collections::HashSet::new();
        tokens
            .iter()
            .filter(|t| matches!(t.token_type, TokenType::Identifier) && ends_in_inherent_a(&t.text))
            .filter(|t| !known(&t.text) && known(&format!("{}\u{094D}", t.text)))
            .filter(|t| seen.insert(t.position))
            .map(|t| ViramaSuggestion {
                start: t.position,
                end: t.position + t.source_len,
                typed: t.text.clone(),
                suggested: format!("{}\u{094D}", t.text),
            })
            .collect()
    }

    /// A source the parser refused, read word by word for a slip whose
    /// parse error points elsewhere (internal issue 0023). Called only after
    /// parsing has failed, so it never refuses a source that parses.
    fn explain_parse_failure(&self, tokens: &[crate::annotator::LexerToken]) -> Option<String> {
        use crate::types::{Linga, Vachana, Vibhakti};
        let mut m = crate::morphology::MorphologyEngine::new().ok()?;
        let mut form = |stem: &str, g: Linga, v: Vachana, case: Vibhakti| {
            m.decline_with_gender(stem, g, v).ok().and_then(|t| t.forms.get(&case).cloned())
        };
        // Every table's ablative, instrumental and genitive; every column's
        // nominative, with its gender and number.
        let mut ablative = HashMap::new();
        let mut instrumental = HashMap::new();
        let mut genitive = HashMap::new();
        let mut nominative: HashMap<String, (Linga, Vachana)> = HashMap::new();
        for info in self.schema.tables.values() {
            if let Some(f) = form(&info.pratipadika, info.gender, Vachana::Bahu, Vibhakti::Panchami) {
                ablative.insert(f, info.pratipadika.clone());
            }
            if let Some(f) = form(&info.pratipadika, info.gender, Vachana::Bahu, Vibhakti::Tritiya) {
                instrumental.insert(f, info.pratipadika.clone());
            }
            if let Some(f) = form(&info.pratipadika, info.gender, Vachana::Eka, Vibhakti::Shashthi) {
                genitive.insert(f, info.pratipadika.clone());
            }
            for c in info.fields.values() {
                let v = c.vachana.unwrap_or(Vachana::Eka);
                if let Some(f) = form(&c.pratipadika, c.gender, v, Vibhakti::Prathama) {
                    nominative.insert(f, (c.gender, v));
                }
            }
        }
        let join_words = ["मेलनेन", "वाममेलनेन", "दक्षिणमेलनेन", "पूर्णमेलनेन", "सर्वमेलनेन"];
        let is_pronoun = |t: &str| t.starts_with("इत्य");
        for statement in tokens.split(|t| matches!(t.token_type, crate::annotator::TokenType::Purnadanda)) {
            let text = |i: usize| statement.get(i).map_or("", |t| t.text.as_str());
            let at = |i: usize| statement.get(i).map_or(0, |t| t.position);

            // Two tables in the ablative: a sentence reads from one.
            for i in 0..statement.len() {
                if (i == 0 || text(i - 1) == "यत्") && ablative.contains_key(text(i)) {
                    if let Some(second) = ablative.get(text(i + 1)) {
                        // `आपणेभ्यः नाम`: a qualifier in the wrong case, which
                        // the validator names.
                        if self.schema.resolve_column(text(i + 2), Some(second)).is_some() {
                            continue;
                        }
                        let join = self.schema.tables.get(second)
                            .and_then(|info| form(&info.pratipadika, info.gender, Vachana::Bahu, Vibhakti::Tritiya))
                            .unwrap_or_else(|| second.clone());
                        return Some(format!(
                            "`{}` and `{}` at byte offset {} both name a table to read from, and a sentence reads from one table: join the second with `{} सह … इति मेलनेन`",
                            text(i), text(i + 1), at(i + 1), join
                        ));
                    }
                }
            }

            // A join states how its rows meet, then its join word.
            let joins: Vec<usize> = (1..statement.len())
                .filter(|&i| text(i) == "सह" && instrumental.contains_key(text(i - 1)))
                .collect();
            let join_word_count = statement.iter().filter(|t| join_words.contains(&t.text.as_str())).count();
            if joins.len() > join_word_count {
                // The join whose rule is missing: the first not followed,
                // before the next join, by a join word.
                let missing = joins.iter().enumerate().find(|(n, &i)| {
                    let end = joins.get(n + 1).copied().unwrap_or(statement.len());
                    !(i + 1..end).any(|k| join_words.contains(&text(k)))
                });
                if let Some((_, &i)) = missing {
                    return Some(format!(
                        "the join with `{}` at byte offset {} states how its rows meet, and ends with its join word: `{} सह <rule> इति मेलनेन`, the rule naming the attributes that match (`… इत्यनया समा अस्ति`); `{} सह सर्वमेलनेन` pairs every row with every row",
                        text(i - 1), at(i - 1), text(i - 1), text(i - 1)
                    ));
                }
            }

            // Emptiness is said with रिक्त- and the verb, not compared.
            for i in 0..statement.len() {
                let word = text(i);
                if !word.starts_with("रिक्त") {
                    continue;
                }
                let compared = is_pronoun(text(i + 1))
                    || ["रिक्तेन", "रिक्तया", "रिक्तैः", "रिक्ताभिः"].contains(&word)
                    || ["समः", "समा", "समम्"].contains(&text(i + 1));
                if !compared {
                    continue;
                }
                let column = text(i.wrapping_sub(1));
                let expected = nominative.get(column)
                    .and_then(|&(g, v)| crate::validator::expected_adjective("रिक्त", g, v))
                    .unwrap_or_else(|| "रिक्त-".to_string());
                return Some(format!(
                    "`{}` at byte offset {}: an empty value is said with `रिक्त-`, agreeing with the attribute, and `अस्ति` or `नास्ति`: `{} {} अस्ति`",
                    word, at(i), if column.is_empty() { "…" } else { column }, expected
                ));
            }

            // Two items with no च between them, in a sentence with a च-list.
            if statement.iter().any(|t| t.text == "च") {
                for i in 0..statement.len() {
                    if !nominative.contains_key(text(i)) {
                        continue;
                    }
                    // The next item: a column, perhaps with its table's genitive.
                    let (start, end) = if genitive.contains_key(text(i + 1)) && nominative.contains_key(text(i + 2)) {
                        (i + 1, i + 2)
                    } else if nominative.contains_key(text(i + 1)) {
                        (i + 1, i + 1)
                    } else {
                        continue;
                    };
                    // `मूल्यम् भण्डारः इत्यस्मात् …` compares the two.
                    if is_pronoun(text(end + 1)) {
                        continue;
                    }
                    let first_start = if genitive.contains_key(text(i.wrapping_sub(1))) { i - 1 } else { i };
                    let first: Vec<&str> = (first_start..=i).map(text).collect();
                    let second: Vec<&str> = (start..=end).map(text).collect();
                    return Some(format!(
                        "`{}` and `{}` at byte offset {} follow each other with nothing between them: every item of a `च` list takes its own `च`, the last one too: `{} च {} च`",
                        first.join(" "), second.join(" "), at(start), first.join(" "), second.join(" ")
                    ));
                }
            }
        }
        None
    }

    fn compile_string_with_path_unhinted(&mut self, source: &str, _source_path: &Path) -> Result<String> {
        use crate::lexer::tokenize;
        use crate::ssql_parser::{convert_vibhakti_tokens, parse};
        use crate::ast_codegen::AstCodeGen;
        
        // Step 1: Tokenize
        let lexer_tokens = tokenize(source).context("Syntax error")?;
        let positions: Vec<usize> = lexer_tokens.iter().map(|t| t.position).collect();
        Self::check_declarations(source)?;
        if let Some(d) = crate::annotator::misplaced_external_value(&lexer_tokens) {
            return Err(d.into());
        }

        // Every statement ends with the pūrṇavirāma: a source whose last
        // token is anything else has an unfinished final sentence.
        if let Some(last) = lexer_tokens.last() {
            if !matches!(last.token_type, crate::annotator::TokenType::Purnadanda) {
                anyhow::bail!(
                    "Syntax error: the last statement does not end with `।`: add it after its last word, `{}` at byte offset {}",
                    last.text, last.position
                );
            }
        }
        
        // PASS 1: Build Schema using default annotator
        let mut annotator_pass1 = crate::annotator::Annotator::new()?;
        let enriched_tokens_pass1 = annotator_pass1.annotate(lexer_tokens.clone(), &self.schema)?;
        let parser_tokens_pass1 = convert_vibhakti_tokens(enriched_tokens_pass1);
        
        // The schema pass reads the declarations (tables, views, named
        // queries) the file makes. When the file does not parse as a whole,
        // it reads those of the statements that do parse on their own, so
        // a mistake later in the file is reported with its tables known, as
        // it is when the schema is a separate file.
        let mut ddl_stmts = Vec::new();
        let mut cte_decls = Vec::new();
        let mut collect = |stmt: crate::ast::Statement| match stmt {
            crate::ast::Statement::Ddl(ddl) => ddl_stmts.push(ddl),
            crate::ast::Statement::VarDecl { name, value, .. } => cte_decls.push((name, *value)),
            _ => {}
        };
        let read = |node: crate::ast::AstNode, collect: &mut dyn FnMut(crate::ast::Statement)| match node {
            crate::ast::AstNode::QueryBatch { statements, .. } => statements.into_iter().for_each(|s| collect(s)),
            crate::ast::AstNode::Statement(stmt) => collect(stmt),
        };

        match parse(parser_tokens_pass1.clone()) {
            Ok(node) => read(node, &mut collect),
            // A parse that ran out of time is not tried again piece by piece.
            Err(errors) if errors.iter().any(|e| e.starts_with("Parsing this statement took")) => {}
            // Pass 2 reports the errors, with what is collected here.
            Err(_) => {
                for statement in parser_tokens_pass1.split_inclusive(|t| matches!(t, crate::ssql_parser::Token::Purnadanda)) {
                    if let Ok(node) = parse(statement.to_vec()) {
                        read(node, &mut collect);
                    }
                }
            }
        }

        drop(annotator_pass1); // Release pass-1 annotator before PASS 2
        
        // Update Schema with parsed DDLs
        if !ddl_stmts.is_empty() {
            self.schema.update_from_ddl(&ddl_stmts, &self.config.dialect)?;
            self.register_views(&ddl_stmts)?;
        }

        // Register CTE schemas in self.schema
        for (cte_name, value_expr) in cte_decls {
            match value_expr {
                crate::ast::Expression::Subquery(dql) => {
                    let default_ctx = dql.source.table.pratipadika.as_str();
                    // Also pass the CTE's own JOINed tables (already in
                    // scope here) so register_cte can scope its bare-column
                    // fallback search to the query's actual tables, not just
                    // the primary FROM-source.
                    let joined_ctxs: Vec<String> = dql.joins.iter().map(|j| j.table.pratipadika.clone()).collect();
                    self.schema.register_cte(&cte_name, &dql.select.columns, Some(default_ctx), &joined_ctxs)?;
                },
                crate::ast::Expression::SetOp(set_op) => {
                    if !set_op.queries.is_empty() {
                        if let crate::ast::Expression::Subquery(ref dql) = set_op.queries[0] {
                            let default_ctx = dql.source.table.pratipadika.as_str();
                            let joined_ctxs: Vec<String> = dql.joins.iter().map(|j| j.table.pratipadika.clone()).collect();
                            self.schema.register_cte(&cte_name, &dql.select.columns, Some(default_ctx), &joined_ctxs)?;
                        }
                    }
                },
                _ => {}
            }
        }
        
        // PASS 2: Full Parse with Real Schema
        let raw_tokens = lexer_tokens.clone();
        let mut annotator = crate::annotator::Annotator::new()?;
        let enriched_tokens = annotator.annotate(lexer_tokens, &self.schema)?;
        let parser_tokens = convert_vibhakti_tokens(enriched_tokens);

        let mut ast = crate::ssql_parser::parse_checked(parser_tokens)
            .map_err(|errors| {
                crate::declaration_check::keyword_used_as_name(source)
                    .or_else(|| self.explain_parse_failure(&raw_tokens))
                    .map(|m| anyhow::anyhow!("Syntax error: {}", m))
                    // The first error is the cause; later ones follow from
                    // the parser's attempts to read past it (0023).
                    .unwrap_or_else(|| anyhow::anyhow!("Syntax error: {}", spans_to_offsets(errors.first().map_or("", String::as_str), &positions, source.len())))
            })?;

        normalize_udf_select_columns(&mut ast, &self.schema);
        
        // Step 4: Validate (Schema-First Check)
        // Its messages place a word by its tokens (` at a..b`), which become
        // byte offsets here, as a parse error's do.
        let mut validator = crate::validator::Validator::new(&self.schema);
        validator.validate(&ast)
            .map_err(|e| anyhow::anyhow!("{}", spans_to_offsets(&format!("{:#}", e), &positions, source.len())))?;
        
        // Every finding of the validator fails the compile. Each message
        // carries its own label (`Grammar error: …`, `Name error: …`).
        if !validator.warnings.is_empty() {
            return Err(anyhow::anyhow!("{}", spans_to_offsets(&validator.warnings.join("\n"), &positions, source.len())));
        }
        

        // Lower transient SanskritComparison nodes to standard BinaryOp nodes
        ast.lower_ast();

        // Step 5: Semantic Resolution (Existing)
        let resolver = crate::resolution::SemanticResolver::new(&self.schema);
        resolver.resolve(&mut ast);

        if self.config.dump_ast {
            self.dumps.push(format!("=== AST ===\n{:#?}", ast));
        }
        if self.config.dump_symtable {
            let dump = self.symbol_table_dump(&ast, &annotator.symbol_table);
            self.dumps.push(dump);
        }
        
        // Step 4: Transform AST (Resolve Identifiers to SQL Names)
        let mut transformer = crate::ast_transformer::AstTransformer::new(&self.schema, &annotator.symbol_table);
        match &mut ast {
            crate::ast::AstNode::QueryBatch { statements, .. } => {
                for stmt in statements {
                    transformer.transform_statement(stmt)?;
                }
            },
            crate::ast::AstNode::Statement(stmt) => {
                 transformer.transform_statement(stmt)?;
            }
        }
        
        if self.config.dump_resolved {
            self.dumps.push(format!("=== Resolved AST ===\n{:#?}", ast));
        }

        // Extract parameters and statements
        let (parameters, statements) = match ast {
            crate::ast::AstNode::QueryBatch { parameters, statements, .. } => (parameters, statements),
            crate::ast::AstNode::Statement(stmt) => (vec![], vec![stmt]),
        };
        // self.schema is already fully populated (update_from_ddl ran in
        // Pass 1, above), so every CREATE TABLE's FK targets can already be
        // resolved to physical names - safe to reorder before emission.
        let statements = topo_sort_table_creates(statements, &self.schema);

        let param_names: Vec<String> = parameters.iter().map(|p| p.name.text.clone()).collect();

        // Step 4: Generate SQL using codegen
        let mut codegen = AstCodeGen::new(self.adaptor.as_ref(), &self.schema, param_names.clone());
        
        let mut sql_parts: Vec<String> = Vec::new();
        // What each statement's external values meet, one entry per SQL part.
        let mut part_contexts: Vec<HashMap<usize, Vec<crate::ast_codegen::ParamContext>>> = Vec::new();
        let mut ctes: Vec<String> = Vec::new();
        let mut has_recursive_cte = false;
        for stmt in statements {
                let parts_before = sql_parts.len();
                let result = (|| -> Result<()> {
                match stmt {
                    crate::ast::Statement::VarDecl { name, value, is_recursive, cycle_col } => {
                        // Set codegen recursive context
                        codegen.is_recursive_cte = is_recursive;
                        codegen.cycle_col = cycle_col.clone();
                        codegen.cte_name = name.text.clone();
                        if is_recursive {
                            has_recursive_cte = true;
                        }

                        // Convert VarDecl to CTE
                        let sql = match *value {
                            crate::ast::Expression::Subquery(dql) => {
                                codegen.generate_dql_raw(&dql).context("Failed to generate CTE SQL")?
                            },
                            crate::ast::Expression::SetOp(set_op) => {
                                codegen.generate_set_op(&set_op).context("Failed to generate CTE SetOp SQL")?
                            },
                            expr => {
                                // Try to generate simple SELECT <expr>
                                // Note: If expr uses columns without FROM, SQL might fail, but we allow generation.
                                codegen.generate_expression(&expr, None, None).context("Failed to generate CTE Expression")?
                            }
                        };

                        let cte_sql = format!("{} AS (\n{}\n)", name.text, sql);
                        ctes.push(cte_sql);

                        // Reset codegen recursive context
                        codegen.is_recursive_cte = false;
                        codegen.cycle_col = None;
                        codegen.cte_name = String::new();
                    },
                    crate::ast::Statement::Dql(dql) => {
                         let mut sql = codegen.generate_dql(&dql).context("Code generation failed")?;
                         
                         // Prepend CTEs if any
                         if !ctes.is_empty() {
                             let with_keyword = if has_recursive_cte { "WITH RECURSIVE" } else { "WITH" };
                             let with_clause = format!("{} {}\n", with_keyword, ctes.join(",\n"));
                             sql = format!("{}{}", with_clause, sql);
                             ctes.clear(); // Consumed
                             has_recursive_cte = false;
                         }
                         sql_parts.push(sql);
                    },
                    crate::ast::Statement::SetOp(set_op) => {
                         let sql_inner = codegen.generate_set_op(&set_op).context("Code generation failed for SetOp")?;
                         let mut sql = format!("{};\n", sql_inner); // Add semicolon manually if generate_set_op doesn't

                         if !ctes.is_empty() {
                             let with_clause = format!("WITH {}\n", ctes.join(",\n"));
                             sql = format!("{}{}", with_clause, sql);
                             ctes.clear();
                         }
                         sql_parts.push(sql);
                    },
                    crate::ast::Statement::Dml(dml) => {
                         let mut sql = codegen.generate_dml(&dml).context("Code generation failed for DML")?;
                         if !ctes.is_empty() {
                             let with_clause = format!("WITH {}\n", ctes.join(",\n"));
                             sql = format!("{}{}", with_clause, sql);
                             ctes.clear();
                         }
                         sql_parts.push(sql);
                    },
                    crate::ast::Statement::Explain(inner) => {
                         let mut sql = codegen.generate_explain(&inner).context("Code generation failed for EXPLAIN")?;
                         if !ctes.is_empty() {
                             let with_clause = format!("WITH {}\n", ctes.join(",\n"));
                             sql = format!("{}{}", with_clause, sql);
                             ctes.clear();
                         }
                         sql_parts.push(sql);
                    },
                    crate::ast::Statement::Ddl(ddl) => {
                         let sql = codegen.generate_ddl(&ddl).context("Code generation failed for DDL")?;
                         ctes.clear(); 
                         if !sql.is_empty() {
                             sql_parts.push(sql);
                         }
                    },
                    crate::ast::Statement::Tcl(tcl) => {
                         let sql = codegen.generate_tcl(&tcl).context("Code generation failed for TCL")?;
                         ctes.clear();
                         if !sql.is_empty() {
                             sql_parts.push(sql);
                         }
                    },
                    _ => {
                        bail!("Unsupported statement type for code generation: {:?}", stmt);
                    }
                }
                Ok(())
                })();
                result?;
                if sql_parts.len() > parts_before {
                    part_contexts.push(std::mem::take(&mut codegen.param_contexts));
                }
        }
        
        // Placeholders are numbered per SQL statement (a CTE and the query it
        // belongs to are one), in declaration order: an application binds the
        // values a statement names, in the order they were declared.
        self.statement_parameters.clear();
        let mut numbered = Vec::new();
        for (part, contexts) in sql_parts.into_iter().zip(part_contexts) {
            let (sql, indices) = codegen.number_placeholders(&part);
            let mut bound = Vec::new();
            for index in indices {
                bound.push(StatementParameter {
                    name: param_names[index].clone(),
                    sql_type: external_value_type(&param_names[index], contexts.get(&index).map(Vec::as_slice).unwrap_or(&[]))?,
                });
            }
            // The binding order, for whoever runs the statement: `?1`/`$1`
            // first, each by its declared name and the type its column gives.
            let sql = if bound.is_empty() {
                sql
            } else {
                let sigil = if self.adaptor.name() == "postgres" { '$' } else { '?' };
                let list = bound.iter().enumerate().map(|(i, p)| match &p.sql_type {
                    Some(t) => format!("{}{} = {} ({})", sigil, i + 1, p.name, t),
                    None => format!("{}{} = {}", sigil, i + 1, p.name),
                }).collect::<Vec<_>>().join(", ");
                format!("-- Bind: {}\n{}", list, sql)
            };
            self.statement_parameters.push(bound);
            numbered.push(sql);
        }
        let sql_parts = numbered;
        if let Some(unused) = param_names.iter().enumerate().find(|(i, _)| !codegen.used_params.contains(i)) {
            return Err(crate::diagnostics::Diagnostic::ExternalValueUnused { name: unused.1.clone() }.into());
        }

        let sql = sql_parts.join("\n");
        
        // Add header comments
        let header = format!(
            "-- Generated SQL from SSQL (v2 compiler)\n-- Dialect: {}\n\n",
            self.adaptor.name()
        );
        
        Ok(format!("{}{}", header, sql))
    }
    
    /// Compile `source` against the schema exactly as it was loaded, and
    /// leave that schema unchanged afterwards. `compile_string` registers a
    /// query's in-file DDL and CTEs into `self.schema`; a long-lived compiler
    /// (the Python binding, an editor) must not let one query's CTEs make a
    /// later query that merely names them compile.
    pub fn compile_isolated(&mut self, source: &str) -> Result<String> {
        let loaded_schema = self.schema.clone();
        let result = self.compile_string(source);
        self.schema = loaded_schema;
        self.alias_counter = 0;
        result
    }

    /// Compile SSQL source string to SQL (legacy wrapper)
    pub fn compile_string(&mut self, source: &str) -> Result<String> {
        // Just use a dummy path for internal calls if needed, or modify to Option
        self.compile_string_with_path(source, Path::new("inline.ssql"))
    }

    /// Analyze SSQL source string for LSP
    pub fn analyze_string(&self, source: &str) -> Result<crate::analysis::AnalysisData> {
        use crate::lexer::tokenize;
        use crate::ssql_parser::{convert_vibhakti_tokens, parse};
        use crate::analysis::{SymbolCollector, AnalysisData};
        
        // 1. Tokenize
        let lexer_tokens = tokenize(source).context("Syntax error")?;
        let positions: Vec<usize> = lexer_tokens.iter().map(|t| t.position).collect();
        
        // 2. Annotate
        // Annotator::new() might not be needed if static, but following compile_string_with_path
        let mut annotator = crate::annotator::Annotator::new()?;
        let enriched_tokens = annotator.annotate(lexer_tokens, &self.schema)?;
        let parser_tokens = convert_vibhakti_tokens(enriched_tokens);
        
        // 3. Parse
        let ast = parse(parser_tokens)
            .map_err(|errors| {
                crate::declaration_check::keyword_used_as_name(source)
                    .map(|m| anyhow::anyhow!("Syntax error: {}", m))
                    .unwrap_or_else(|| anyhow::anyhow!("Syntax error: {}", spans_to_offsets(&errors.join("; "), &positions, source.len())))
            })?;
            
        // 4. Collect Symbols
        let mut collector = SymbolCollector::new(&self.schema);
        collector.analyze(&ast)?;
        
        // 5. Build Schema Metadata
        let mut tables = Vec::new();
        for (name, table_def) in &self.schema.tables {
             let columns = table_def.fields.keys().cloned().collect();
             tables.push(crate::analysis::TableMetadata {
                 name: name.clone(),
                 columns,
             });
        }
        
        Ok(AnalysisData {
            symbols: collector.symbols,
            schema_metadata: crate::analysis::SchemaMetadata { tables },
        })
    }

    /// The symbol table as `--dump-symtable` shows it: each identifier the
    /// query uses, then every declared symbol with its forms.
    fn symbol_table_dump(&self, ast: &crate::ast::AstNode, st: &crate::symbol_table::SymbolTable) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let _ = writeln!(out, "=== Symbol Table ===");
        let _ = writeln!(out, "{:<20} | {:<20} | {:<15} | {:<20}", "Token", "Pratipadika", "Type", "Source");
        let _ = writeln!(out, "{}", "-".repeat(80));
        self.analyze_symbols_with_callback(ast, |id, source| {
            let _ = writeln!(out, "{:<20} | {:<20} | {:<15?} | {:<20}", id.text, id.pratipadika, id.symbol_type, source);
        });
        let _ = writeln!(out, "\n=== Declared Symbols ===");
        for key in st.all_identifiers() {
            if let Some(entry) = st.get(key) {
                let _ = writeln!(out, "\n[{}] stem {}, {:?} {:?}", key, entry.pratipadika, entry.linga, entry.vachana);
                let mut forms: Vec<_> = entry.forms.iter().collect();
                forms.sort_by_key(|f| *f.0 as u8);
                for (vibhakti, form) in forms {
                    let _ = writeln!(out, "    {:<12}: {}", format!("{:?}", vibhakti), form);
                }
            }
        }
        out
    }

    fn analyze_symbols_with_callback<F>(&self, ast: &crate::ast::AstNode, mut callback: F) 
    where F: FnMut(&crate::ast::Identifier, &str) 
    {
         match ast {
            crate::ast::AstNode::QueryBatch { statements, .. } => {
                for stmt in statements {
                    match stmt {
                        crate::ast::Statement::Dql(dql) => self.visit_dql_with_callback(dql, &mut callback),
                        crate::ast::Statement::SetOp(set_op) => {
                            for q in &set_op.queries {
                                 // Now q is Expression
                                 self.visit_expression_with_callback(q, &mut callback);
                            }
                        },
                        _ => {}
                    }
                }
            },
            crate::ast::AstNode::Statement(stmt) => {
                match stmt {
                    crate::ast::Statement::Dql(dql) => self.visit_dql_with_callback(dql, &mut callback),
                    crate::ast::Statement::SetOp(set_op) => {
                        for q in &set_op.queries {
                             self.visit_expression_with_callback(q, &mut callback);
                        }
                    },
                    _ => {}
                }
            }
        }
    }

    fn visit_dql_with_callback<F>(&self, dql: &crate::ast::DqlStatement, callback: &mut F) 
    where F: FnMut(&crate::ast::Identifier, &str)
    {
        // Source
        self.visit_identifier_with_callback(&dql.source.table, callback);
        
        // Select
        for col in &dql.select.columns {
            self.visit_expression_with_callback(&col.expr, callback);
        }
        
        // Where
        if let Some(w) = &dql.where_clause {
            self.visit_expression_with_callback(&w.condition, callback);
        }

        // Group By
        if let Some(g) = &dql.group_by {
            for expr in &g.expressions {
                self.visit_expression_with_callback(expr, callback);
            }
        }

        // Order By
        if let Some(o) = &dql.order_by {
            for item in &o.items {
                self.visit_expression_with_callback(&item.expr, callback);
            }
        }
        
        // Limit
        if let Some(l) = &dql.limit {
            self.visit_expression_with_callback(&l.count, callback);
        }
    }

    fn visit_expression_with_callback<F>(&self, expr: &crate::ast::Expression, callback: &mut F) 
    where F: FnMut(&crate::ast::Identifier, &str)
    {
        match expr {
            crate::ast::Expression::Cast { expr, .. } => self.visit_expression_with_callback(expr, callback),
            crate::ast::Expression::Identifier(id) => self.visit_identifier_with_callback(id, callback),
            crate::ast::Expression::FieldAccess { object, field } => {
                 self.visit_expression_with_callback(object, callback);
                 self.visit_identifier_with_callback(field, callback);
            },
            crate::ast::Expression::BinaryOp { left, right, .. } => {
                self.visit_expression_with_callback(left, callback);
                self.visit_expression_with_callback(right, callback);
            },
            crate::ast::Expression::SanskritComparison { left, right, .. } => {
                self.visit_expression_with_callback(left, callback);
                self.visit_expression_with_callback(right, callback);
            },
            crate::ast::Expression::FunctionCall { args, window, .. } => {
                for arg in args { self.visit_expression_with_callback(arg, callback); }
                if let Some(w) = window {
                    for e in &w.partition_by { self.visit_expression_with_callback(e, callback); }
                    for o in &w.order_by { self.visit_expression_with_callback(&o.expr, callback); }
                }
            },
            crate::ast::Expression::Wildcard => {}, // No identifiers in wildcard
            crate::ast::Expression::Aggregate { expr, .. } => {
                 self.visit_expression_with_callback(expr, callback);
            },
            crate::ast::Expression::Case { cases } => {
                for arm in cases {
                    if let Some(cond) = &arm.condition { self.visit_expression_with_callback(cond, callback); }
                    self.visit_expression_with_callback(&arm.result, callback);
                }
            },
            crate::ast::Expression::LogicalOp { left, right, .. } => {
                self.visit_expression_with_callback(left, callback);
                self.visit_expression_with_callback(right, callback);
            },
            crate::ast::Expression::Subquery(dql) => {
                self.visit_dql_with_callback(dql, callback);
            },
            crate::ast::Expression::Between { expr, low, high, .. } => {
                self.visit_expression_with_callback(expr, callback);
                self.visit_expression_with_callback(low, callback);
                self.visit_expression_with_callback(high, callback);
            },
            crate::ast::Expression::Exists { subquery, .. } => {
                self.visit_dql_with_callback(subquery, callback);
            },
            crate::ast::Expression::SetOp(set_op) => {
                 for q in &set_op.queries {
                     self.visit_expression_with_callback(q, callback);
                 }
            },
            crate::ast::Expression::Literal(_) => {},
            crate::ast::Expression::NamedArg { value, .. } => {
                self.visit_expression_with_callback(value, callback);
            },
        }
    }

    fn visit_identifier_with_callback<F>(&self, id: &crate::ast::Identifier, callback: &mut F)
    where F: FnMut(&crate::ast::Identifier, &str)
    {
        // Determine source
        let source = if self.schema.resolve_pratipadika(&id.text).is_some() {
            "schema.सं (table)"
        } else if self.schema.tables.contains_key(&id.pratipadika) {
             "schema.सं (stem)"
        } else if self.is_toml_field(id) {
             "schema.सं (column)"
        } else if id.symbol_type == crate::types::SymbolType::Table || id.symbol_type == crate::types::SymbolType::Column {
             "query (nominative)"
        } else {
             "query"
        };
        
        callback(id, source);
    } 

    fn is_toml_field(&self, id: &crate::ast::Identifier) -> bool {
        for table in self.schema.tables.values() {
             if table.fields.contains_key(&id.text) || table.fields.contains_key(&id.pratipadika) {
                 return true;
             }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_excerpt_marks_the_word_in_its_line() {
        let source = "पुस्तकेभ्यः\nशीर्षकम् च आह्रियताम् ।\n";
        let at = source.find("आह्रियताम्").unwrap();
        let shown = with_excerpts(&format!("Grammar error: `आह्रियताम्` at byte offset {} is singular", at), source);
        assert_eq!(
            shown,
            "Grammar error: `आह्रियताम्` at line 2, column 12 is singular\n  |\n2 | शीर्षकम् च »आह्रियताम्« ।"
        );
        // A stray mark is marked alone; a message with no place gets no excerpt.
        let source = "पुस्तकेभ्यः शीर्षकम्, मूल्यम् ।";
        let at = source.find(',').unwrap();
        assert!(with_excerpts(&format!("Syntax error: comma at byte offset {}", at), source).ends_with("शीर्षकम्»,« मूल्यम् ।"));
        assert_eq!(with_excerpts("Name error: no place", source), "Name error: no place");
    }

    #[test]
    fn test_compiler_creation() {
        let config = CompilerConfig {
            dialect: "postgres".to_string(),
            verbose: false,
            dump_ast: false,
            dump_resolved: false,
            dump_symtable: false,
        };
        
        let compiler = Compiler::new(config).unwrap();
        // Since schema is default, it has no tables initially
        assert!(compiler.schema.tables.is_empty());
    }
}

/// Replace each token range ` at a..b` in a parse error with the source byte
/// offset of token `a` (` at byte offset N`), the position every front end
/// turns into a line and column.
pub(crate) fn spans_to_offsets(message: &str, positions: &[usize], source_len: usize) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(i) = rest.find(" at ") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 4..];
        let start: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let tail = &after[start.len()..];
        if !start.is_empty() && tail.starts_with("..") {
            let end: String = tail[2..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(token) = start.parse::<usize>() {
                let offset = positions.get(token).copied().unwrap_or(source_len);
                out.push_str(&format!(" at byte offset {}", offset));
                rest = &tail[2 + end.len()..];
                continue;
            }
        }
        out.push_str(" at ");
        rest = after;
    }
    out.push_str(rest);
    out
}

/// A word written without the final virāma that would make it an SSQL
/// word (`Compiler::missing_virama_suggestions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViramaSuggestion {
    /// Byte range of the word in the source.
    pub start: usize,
    pub end: usize,
    pub typed: String,
    pub suggested: String,
}

/// Each line of `message` that places something at a byte offset, followed
/// by that line of `source` with the word there between `»` and `«`:
///
/// ```text
/// Grammar error: `आह्रियेताम्` at line 1, column 41 is dual …
///   |
/// 1 | पुस्तकेभ्यः शीर्षकम् च मूल्यम् च भाषा च »आह्रियेताम्« ।
/// ```
///
/// The word is marked in the line, not by carets under it: terminals do not
/// agree on how many cells a Devanagari vowel sign takes, so carets could
/// stand under the wrong letters. Offsets become line and column, as in
/// `offsets_to_line_col`.
pub fn with_excerpts(message: &str, source: &str) -> String {
    const MARKER: &str = "byte offset ";
    let mut out = Vec::new();
    for line in message.lines() {
        out.push(offsets_to_line_col(line, source));
        let Some(i) = line.find(MARKER) else { continue };
        let digits: String = line[i + MARKER.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(offset) = digits.parse::<usize>() else { continue };
        if offset >= source.len() || !source.is_char_boundary(offset) {
            continue;
        }
        let start = source[..offset].rfind('\n').map_or(0, |n| n + 1);
        let end = source[offset..].find('\n').map_or(source.len(), |n| offset + n);
        // A word up to the next space; a stray punctuation mark (`(`, `,`) alone.
        let rest = &source[offset..end];
        let word_len: usize = match rest.chars().next() {
            Some(c) if c.is_ascii_punctuation() && c != '"' => c.len_utf8(),
            _ => rest.chars().take_while(|c| !c.is_whitespace()).map(char::len_utf8).sum(),
        };
        let marked = format!(
            "{}»{}«{}",
            &source[start..offset],
            &source[offset..offset + word_len],
            &source[offset + word_len..end]
        );
        let number = (source[..offset].matches('\n').count() + 1).to_string();
        out.push(format!("{} |", " ".repeat(number.len())));
        out.push(format!("{} | {}", number, marked.trim_end()));
    }
    out.join("\n")
}

/// Replace each "byte offset N" in a message with "line L, column C" of
/// `source`, for people reading the error.
pub fn offsets_to_line_col(message: &str, source: &str) -> String {
    const MARKER: &str = "byte offset ";
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(i) = rest.find(MARKER) {
        out.push_str(&rest[..i]);
        let after = &rest[i + MARKER.len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        match digits.parse::<usize>() {
            Ok(offset) => {
                let before = &source[..offset.min(source.len())];
                let line = before.matches('\n').count() + 1;
                let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
                out.push_str(&format!("line {}, column {}", line, column));
                rest = &after[digits.len()..];
            }
            Err(_) => {
                out.push_str(MARKER);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
