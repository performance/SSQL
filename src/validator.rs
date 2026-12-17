
//! # SSQL Validator
//!
//! Checks the AST for compliance with the schema (built from native SSQL
//! DDL, see `schema.rs`) - specifically, ensures that all defined Aliases
//! and CTEs correspond to a known Pratipadika in the SymbolTable.

use crate::ast::{AstNode, Statement, DqlStatement, Expression, SetOpStatement};
use crate::schema::Schema;
use crate::types::{Linga, Vachana, Vibhakti};
use crate::diagnostics::{Diagnostic, KindMeeting, Location, ValueKind, VerbAction};
use anyhow::Result;
use std::collections::HashMap;

#[derive(Debug)]
pub struct ValidationDiagnostic {
    pub identifier: String,
    pub suggested_pratipadika: Option<String>,
    pub suggested_gender: Option<String>,
    pub context: String, // "CTE" or Scope Name (e.g. "PustakaSankhya")
}

pub struct Validator<'a> {
    schema: &'a Schema,
    diagnostics: Vec<ValidationDiagnostic>,
    current_scope: Option<String>,
    current_table_context: Option<String>,
    pub warnings: Vec<String>,
    cte_columns: HashMap<String, Vec<(Option<Linga>, Option<Vachana>, Option<String>)>>,
    /// The gender each CTE is declared in (`… इति पुंलिङ्गम् बहुवचनम्`), so a
    /// CTE read in the singular is told its plural.
    cte_genders: HashMap<String, Linga>,
    /// The number each CTE is declared in: plural for a collection of rows,
    /// singular for one value (`check_single_value`).
    cte_numbers: HashMap<String, Vachana>,
    // Reserved builtin function names (e.g. स्थानम्,
    // श्रेणी) are already rejected with a clear error when used as a DDL
    // stem declaration (see ssql_parser::ddl::parse_stem_gender_vachana),
    // but a SELECT-item alias colliding with the same reserved words is not
    // caught during parsing and would otherwise surface as a confusing,
    // unrelated downstream parser error. Collected here (rather than returned directly
    // from visit_dql, which would require threading Result through the
    // whole visitor) and surfaced as a hard error at the end of validate().
    // So is a table or CTE read in the singular (`check_collection_plural`).
    errors: Vec<String>,
    /// The names declared with `बाह्या सञ्ज्ञा`, which a LIMIT or OFFSET may
    /// take as its count.
    external_values: Vec<String>,
    /// The tables (stems) the query being visited reads: its source and joins.
    statement_tables: Vec<String>,
}

impl<'a> Validator<'a> {
    pub fn new(schema: &'a Schema) -> Self {
        Self {
            schema,
            diagnostics: Vec::new(),
            current_scope: None,
            current_table_context: None,
            warnings: Vec::new(),
            cte_columns: HashMap::new(),
            cte_genders: HashMap::new(),
            cte_numbers: HashMap::new(),
            errors: Vec::new(),
            external_values: Vec::new(),
            statement_tables: Vec::new(),
        }
    }

    pub fn validate(&mut self, ast: &AstNode) -> Result<Vec<ValidationDiagnostic>> {
        self.diagnostics.clear();
        self.warnings.clear();
        self.cte_columns.clear();
        self.cte_genders.clear();
        self.cte_numbers.clear();
        self.errors.clear();
        self.visit_ast(ast);
        if let Some(msg) = self.errors.first() {
            anyhow::bail!("{}", msg);
        }
        Ok(std::mem::take(&mut self.diagnostics))
    }

    /// The columns written are the subject of the passive verb, so its number
    /// agrees with how many there are, exactly as a SELECT's verb does:
    /// `शीर्षकम् "…" इति च मूल्यम् ३० इति च निवेश्येताम्` (two columns, dual).
    fn check_dml_verb_agreement(&mut self, dml: &crate::ast::DmlStatement) {
        fn list_len(expr: &Expression) -> usize {
            match expr {
                Expression::LogicalOp { left, op: crate::ast::LogicalOperator::And, right } => list_len(left) + list_len(right),
                _ => 1,
            }
        }
        let (count, verb, forms, action) = match dml {
            crate::ast::DmlStatement::Insert { values, verb, .. } => {
                (list_len(values), verb, ["निवेश्यताम्", "निवेश्येताम्", "निवेश्यन्ताम्"], VerbAction::Insert)
            }
            crate::ast::DmlStatement::InsertSelect { columns, query, verb, .. } => {
                let n = columns.as_ref().map(|c| c.len()).unwrap_or(query.select.columns.len());
                (n, verb, ["निवेश्यताम्", "निवेश्येताम्", "निवेश्यन्ताम्"], VerbAction::Insert)
            }
            crate::ast::DmlStatement::Update { set_clause, verb, .. } => {
                (list_len(&set_clause.assignments), verb, ["परिवर्त्यताम्", "परिवर्त्येताम्", "परिवर्त्यन्ताम्"], VerbAction::Update)
            }
            crate::ast::DmlStatement::Delete { .. } => return,
        };
        let expected = match count {
            1 => forms[0],
            2 => forms[1],
            _ => forms[2],
        };
        if verb != expected {
            let verb_number = [Vachana::Eka, Vachana::Dvi, Vachana::Bahu].into_iter().zip(forms).find(|(_, f)| f == verb).map(|(n, _)| n);
            self.warnings.push(Diagnostic::VerbNumber {
                verb: verb.to_string(),
                verb_number,
                action,
                count,
                expected: expected.to_string(),
                location: None,
            }.labelled());
        }
    }

    fn visit_ast(&mut self, ast: &AstNode) {
        match ast {
            AstNode::QueryBatch { statements, parameters, .. } => {
                self.external_values = parameters.iter().map(|p| p.name.text.clone()).collect();
                // An external value named like a column reads as that column
                // wherever the column could stand (`col = col`, `SET ? = ?`).
                for p in parameters {
                    let column = self.schema.resolve_column(&p.name.text, None)
                        .or_else(|| self.schema.resolve_column(&p.name.pratipadika, None));
                    if let Some((sql_name, _, _)) = column {
                        self.warnings.push(format!(
                            "Grammar error: the external value `{}` has the name of the column `{}`; give it a name of its own",
                            p.name.text, sql_name
                        ));
                    }
                }
                // A CTE belongs to the one statement after it (it is emitted
                // as that statement's WITH); a later statement naming it got
                // SQL with no such table.
                let mut pending: Vec<String> = Vec::new();
                let mut consumed: Vec<String> = Vec::new();
                for stmt in statements {
                    if let Statement::VarDecl { name, .. } = stmt {
                        consumed.retain(|c| c != &name.pratipadika);
                        pending.push(name.pratipadika.clone());
                    } else {
                        let mut tables = Vec::new();
                        Self::statement_tables(stmt, &mut tables);
                        if let Some(t) = tables.iter().find(|t| consumed.contains(t)) {
                            self.warnings.push(format!(
                                "Grammar error: `{}` was declared for the statement before; a declaration belongs to the one statement after it, so declare it again here",
                                t
                            ));
                        }
                        consumed.append(&mut pending);
                    }
                    self.check_statement_has_verb(stmt);
                    self.visit_statement(stmt);
                }
            },
            AstNode::Statement(stmt) => {
                self.check_statement_has_verb(stmt);
                self.visit_statement(stmt);
            }
        }
    }

    /// A query is a sentence, and a Sanskrit sentence needs its verb: a
    /// top-level SELECT or CTE body without आह्रियताम्/-येताम्/-न्ताम् is
    /// incomplete, not an abbreviation.
    fn check_statement_has_verb(&mut self, stmt: &Statement) {
        let dql = match stmt {
            Statement::Dql(dql) => Some(dql),
            Statement::VarDecl { value, .. } => match value.as_ref() {
                Expression::Subquery(dql) => Some(dql.as_ref()),
                _ => None,
            },
            _ => None,
        };
        let Some(dql) = dql else { return };
        if dql.verb_token.is_some() {
            return;
        }
        let columns = dql.select.columns.len().max(1);
        let (verb, vachana) = match columns {
            1 => ("आह्रियताम्", Vachana::Eka),
            2 => ("आह्रियेताम्", Vachana::Dvi),
            _ => ("आह्रियन्ताम्", Vachana::Bahu),
        };
        self.warnings.push(Diagnostic::MissingVerb { count: columns, verb, vachana, location: None }.labelled());
    }

    fn visit_statement(&mut self, stmt: &Statement) {
        match stmt {
            Statement::VarDecl { name, value, .. } => {
                // CTE Definition
                // A CTE reaches SQL as its stem (`WITH प्रवाह AS`).
                self.check_name_length(&name.pratipadika);
                
                // Enter Scope
                let previous_scope = self.current_scope.clone();
                self.current_scope = Some(name.pratipadika.clone()); 
                
                self.visit_expression(value);
                
                if let Some(gender) = name.vibhakti_form.linga {
                    self.cte_genders.insert(name.pratipadika.clone(), gender);
                }
                self.cte_numbers.insert(name.pratipadika.clone(), name.vibhakti_form.vachana);
                // A named query declared singular names one value (`मूल्यमाध्यम्`,
                // "the average price"), so its query must give one.
                if name.vibhakti_form.vachana == Vachana::Eka {
                    let shape = match value.as_ref() {
                        Expression::Subquery(dql) => Self::single_value_problem(dql),
                        _ => Some("is not a single query".to_string()),
                    };
                    if let Some(why) = shape {
                        let plural = self.plural_declaration(&name.pratipadika).map(|d| format!(": `{}`", d)).unwrap_or_default();
                        self.errors.push(format!(
                            "Grammar error: `{}` is declared singular, so it names one value, but its query {}; a query that gives rows is a collection, declared plural and named by its rows{}",
                            name.text, why, plural
                        ));
                    }
                }
                // Infer and save columns of this CTE
                if let Some(cols) = self.infer_query_columns(value) {
                    self.cte_columns.insert(name.pratipadika.clone(), cols);
                }
                
                // Exit Scope
                self.current_scope = previous_scope;
            },
            Statement::Dql(dql) => self.visit_dql(dql),
            Statement::SetOp(set_op) => {
                self.visit_set_op(set_op);
            },
            Statement::Dml(dml) => {
                // Rows are written in a table (locative) and removed from it
                // (ablative).
                let (table, case) = match dml {
                    crate::ast::DmlStatement::Insert { table, .. }
                    | crate::ast::DmlStatement::InsertSelect { table, .. }
                    | crate::ast::DmlStatement::Update { table, .. } => (table, Vibhakti::Saptami),
                    crate::ast::DmlStatement::Delete { table, .. } => (table, Vibhakti::Panchami),
                };
                self.check_collection_plural(table, case);
                match dml {
                    crate::ast::DmlStatement::InsertSelect { query, .. } => self.visit_dql(query),
                    crate::ast::DmlStatement::Update { table, where_clause, .. } => {
                        self.visit_dml_filter(table, where_clause.as_ref())
                    }
                    crate::ast::DmlStatement::Delete { table, where_clause } => {
                        self.visit_dml_filter(table, where_clause.as_ref())
                    }
                    crate::ast::DmlStatement::Insert { .. } => {}
                }
                match dml {
                    crate::ast::DmlStatement::Insert { table, values, .. } => self.check_assignment_kinds(table, values),
                    crate::ast::DmlStatement::Update { table, set_clause, .. } => self.check_assignment_kinds(table, &set_clause.assignments),
                    _ => {}
                }
                match dml {
                    crate::ast::DmlStatement::Insert { values, .. } => self.check_value_uses(values),
                    crate::ast::DmlStatement::Update { set_clause, where_clause, .. } => {
                        self.check_value_uses(&set_clause.assignments);
                        if let Some(w) = where_clause {
                            self.check_value_uses(&w.condition);
                        }
                    }
                    crate::ast::DmlStatement::Delete { where_clause: Some(w), .. } => self.check_value_uses(&w.condition),
                    _ => {}
                }
                self.check_dml_verb_agreement(dml);
                self.check_dml_shape(dml);
            },
            Statement::Ddl(ddl) => {
                match ddl {
                    crate::ast::DdlStatement::Create(create_stmt) => {
                        self.check_table_shape(&create_stmt.columns);
                        if let Some(query) = &create_stmt.query {
                            match query.as_ref() {
                                Statement::Dql(dql) => self.visit_dql(dql),
                                Statement::SetOp(_set_op) => self.visit_statement(query),
                                _ => {}
                            }
                        }
                    }
                    crate::ast::DdlStatement::CreateIndex(create_idx) => {
                        let table_name = &create_idx.table_name;
                        let table_p = self.schema.resolve_pratipadika(&table_name.text);
                        if table_p.is_none() {
                            let d = self.table_not_declared(table_name, Vibhakti::Shashthi);
                            self.warnings.push(d.labelled());
                        } else {
                            let table_p_str = table_p.unwrap();
                            for col in &create_idx.columns {
                                if self.schema.resolve_column(&col.name.text, Some(table_p_str)).is_none() {
                                    let d = self.ddl_unknown_column(&col.name, table_name, table_p_str);
                                    self.warnings.push(d.labelled());
                                }
                            }
                        }
                    }
                    crate::ast::DdlStatement::AlterTable(alter_stmt) => {
                        let table_name = &alter_stmt.table_name;
                        let table_p = self.schema.resolve_pratipadika(&table_name.text);
                        if table_p.is_none() {
                            let d = self.table_not_declared(table_name, Vibhakti::Prathama);
                            self.warnings.push(d.labelled());
                        } else {
                            let table_p_str = table_p.unwrap();
                            match &alter_stmt.action {
                                crate::ast::AlterAction::AddColumn(column_def) => {
                                    if self.schema.dialect == "sqlite" {
                                        for constraint in &column_def.constraints {
                                            let marker = match constraint {
                                                crate::ast::Constraint::PrimaryKey => "प्राथमिक",
                                                crate::ast::Constraint::Unique => "अद्वितीय",
                                                crate::ast::Constraint::NotNull => "अनिवार्य",
                                                _ => continue,
                                            };
                                            self.warnings.push(Diagnostic::TargetCannotAddColumn {
                                                word: column_def.name.text.clone(),
                                                marker,
                                                location: Location::tokens(column_def.name.span),
                                            }.labelled());
                                        }
                                    }
                                }
                                crate::ast::AlterAction::DropColumn(col_name) => {
                                    if self.schema.resolve_column(&col_name.text, Some(table_p_str)).is_none() {
                                        let d = self.ddl_unknown_column(col_name, table_name, table_p_str);
                                        self.warnings.push(d.labelled());
                                    }
                                }
                                crate::ast::AlterAction::RenameColumn { old_name, .. } => {
                                    if self.schema.resolve_column(&old_name.text, Some(table_p_str)).is_none() {
                                        let d = self.ddl_unknown_column(old_name, table_name, table_p_str);
                                        self.warnings.push(d.labelled());
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    crate::ast::DdlStatement::CreateUdf(udf_stmt) => {
                        {
                            let param_count = udf_stmt.params.len();
                            let (expected_verb, vachana) = match param_count {
                                1 => ("दीयते", Vachana::Eka),
                                2 => ("दीयेते", Vachana::Dvi),
                                _ => ("दीयन्ते", Vachana::Bahu),
                            };
                            if udf_stmt.param_verb != expected_verb {
                                self.warnings.push(Diagnostic::ParameterVerb {
                                    function: udf_stmt.name.text.clone(),
                                    count: param_count,
                                    verb: udf_stmt.param_verb.clone(),
                                    vachana,
                                    expected: expected_verb,
                                    location: Location::tokens(udf_stmt.name.span),
                                }.labelled());
                            }
                        }
                    }
                    _ => {}
                }
            },
            Statement::Tcl(_tcl) => {}
            _ => {}
        }
    }

    /// An index or ALTER TABLE on a word that names no declared table.
    /// `case` is the case the table stands in (a DDL name carries none of
    /// its own): the nominative in ALTER TABLE, the genitive in an index.
    fn table_not_declared(&self, table: &crate::ast::Identifier, case: Vibhakti) -> Diagnostic {
        // A declared stem spelled nearly the same, in the plural of `case`;
        // else the forms spelled nearly the same.
        let mut near: Vec<String> = crate::diagnostics::nearest(&table.pratipadika, self.schema.tables.keys().map(String::as_str))
            .into_iter()
            .filter_map(|stem| {
                let info = self.schema.tables.get(stem)?;
                crate::morphology::MorphologyEngine::new().ok()?
                    .decline_with_gender(&info.pratipadika, info.gender, Vachana::Bahu).ok()?
                    .forms.get(&case).cloned()
            })
            .collect();
        if near.is_empty() {
            near = self.schema.tables_near(&table.text);
        }
        let tables = if near.is_empty() && self.schema.tables.len() <= 12 { self.schema.table_nominatives() } else { Vec::new() };
        Diagnostic::TableNotDeclared { word: table.text.clone(), near, tables, location: Location::tokens(table.span) }
    }

    /// An index or ALTER TABLE naming a word that is no column of its table.
    fn ddl_unknown_column(&self, column: &crate::ast::Identifier, table: &crate::ast::Identifier, stem: &str) -> Diagnostic {
        let (near, columns) = self.schema.column_suggestions(&[stem.to_string()], &column.text);
        Diagnostic::UnknownColumn {
            word: column.text.clone(),
            table: Some(table.text.clone()),
            columns: if near.is_empty() && columns.len() <= 12 { columns } else { Vec::new() },
            near,
            location: Location::tokens(column.span),
        }
    }

    fn visit_set_op(&mut self, set_op: &SetOpStatement) {
        let mut expected_arity = None;
        let mut expected_cols: Vec<(Linga, Option<String>)> = Vec::new();
        
        for q in &set_op.queries {
            if let Expression::Identifier(named) = q {
                self.check_collection_plural(named, Vibhakti::Prathama);
            }
            self.visit_expression(q);
            // A branch is ordered or limited only as the whole result is:
            // `… LIMIT 2 UNION SELECT …` is not SQL.
            if let Expression::Subquery(branch) = q {
                if branch.order_by.is_some() || branch.limit.is_some() {
                    self.warnings.push("Grammar error: a branch of a set operation cannot be ordered or limited on its own; order or limit the combined result".to_string());
                }
            }
            
            if let Some(cols) = self.infer_query_columns(q) {
                let current_arity = cols.len();
                if let Some(arity) = expected_arity {
                    if current_arity != arity {
                        self.warnings.push(Diagnostic::SetOperationArity { first: arity, this: current_arity, location: None }.labelled());
                    }
                } else {
                    expected_arity = Some(current_arity);
                }
                
                let current_cols: Vec<(Linga, Option<String>)> = cols
                    .iter()
                    .map(|(g, _, sql_t)| (g.unwrap_or(Linga::Neuter), sql_t.clone()))
                    .collect();
                if expected_cols.is_empty() {
                    expected_cols = current_cols;
                } else {
                    for (i, ((g1, t1), (g2, t2))) in expected_cols.iter().zip(current_cols.iter()).enumerate() {
                        let same_sql_type = match (t1, t2) {
                            (Some(s1), Some(s2)) => s1.eq_ignore_ascii_case(s2),
                            _ => false,
                        };
                        if g1 != g2 && !same_sql_type {
                            self.warnings.push(Diagnostic::SetOperationGender { position: i + 1, first: *g1, this: *g2, location: None }.labelled());
                        } else if let (Some(k1), Some(k2)) = (
                            t1.as_deref().and_then(ValueKind::of_sql_type),
                            t2.as_deref().and_then(ValueKind::of_sql_type),
                        ) {
                            if k1 != k2 && k1 != ValueKind::Boolean && k2 != ValueKind::Boolean {
                                self.warnings.push(Diagnostic::ValueKinds {
                                    first: String::new(),
                                    first_kind: k1,
                                    second: String::new(),
                                    second_kind: k2,
                                    meeting: KindMeeting::Combine(i + 1),
                                    location: None,
                                }.labelled());
                            }
                        }
                    }
                }
            }
        }
    }

    fn infer_query_columns(&mut self, expr: &Expression) -> Option<Vec<(Option<Linga>, Option<Vachana>, Option<String>)>> {
        match expr {
            Expression::Subquery(dql) => {
                let previous_context = self.current_table_context.clone();
                let table_pratipadika = self.schema.resolve_pratipadika(&dql.source.table.text)
                    .unwrap_or(&dql.source.table.text)
                    .to_string();
                self.current_table_context = Some(table_pratipadika.clone());
                
                let mut cols = Vec::new();
                for col in &dql.select.columns {
                    // An aliased column is that noun (`… स्तरः इति आख्या स्तर इति
                    // पुंलिङ्गम् एकवचनम्`), with the gender it declares; a
                    // physical alias (`"level"`) has none.
                    let alias_gender = col.alias_decl.as_ref().map(|d| d.gender);
                    let (expr_gender, vachana) = self.get_expr_gender_and_vachana(&col.expr);
                    let gender = alias_gender.or(expr_gender);
                    let sql_type = self.get_expr_sql_type(&col.expr);
                    cols.push((gender, vachana, sql_type));
                }
                
                self.current_table_context = previous_context;
                Some(cols)
            }
            Expression::Identifier(id) => {
                if let Some(cols) = self.cte_columns.get(&id.pratipadika) {
                    return Some(cols.clone());
                }
                None
            }
            Expression::SetOp(set_op) => {
                if let Some(first_query) = set_op.queries.first() {
                    return self.infer_query_columns(first_query);
                }
                None
            }
            _ => None,
        }
    }

    /// An UPDATE or DELETE filter is checked like a query's: its comparisons
    /// agree with the columns of the target table.
    fn visit_dml_filter(&mut self, table: &crate::ast::Identifier, where_clause: Option<&crate::ast::WhereClause>) {
        let Some(w) = where_clause else { return };
        if Self::has_group_aggregate(&w.condition) {
            self.warnings.push(Self::AGGREGATE_IN_ROW_FILTER.to_string());
        }
        let previous_context = self.current_table_context.clone();
        let table_pratipadika = self.schema.resolve_pratipadika(&table.text)
            .unwrap_or(&table.text)
            .to_string();
        self.current_table_context = Some(table_pratipadika);
        self.visit_expression(&w.condition);
        self.current_table_context = previous_context;
    }

    fn visit_dql(&mut self, dql: &DqlStatement) {
        let tables = std::iter::once(&dql.source.table)
            .chain(dql.joins.iter().map(|j| &j.table))
            .map(|t| self.schema.resolve_pratipadika(&t.text).unwrap_or(&t.pratipadika).to_string())
            .collect();
        let previous_tables = std::mem::replace(&mut self.statement_tables, tables);
        self.visit_dql_clauses(dql);
        self.statement_tables = previous_tables;
    }

    fn visit_dql_clauses(&mut self, dql: &DqlStatement) {
        self.check_dql_shape(dql);
        let previous_context = self.current_table_context.clone();
        let table_pratipadika = self.schema.resolve_pratipadika(&dql.source.table.text)
            .unwrap_or(&dql.source.table.text)
            .to_string();
        self.current_table_context = Some(table_pratipadika.clone());

        // 1. Ablative source check: a table or CTE is read in the ablative
        // plural, since it names a collection of rows (internal issue 0011);
        // a singular is refused by `check_collection_plural`, and a table's
        // dual before parsing (`check_table_not_dual`).
        let source_table = &dql.source.table;
        let is_ablative = source_table.vibhakti_form.vibhakti == Vibhakti::Panchami;
        let refused = self.check_collection_plural(source_table, Vibhakti::Panchami);
        if !refused && (!is_ablative || source_table.vibhakti_form.vachana != Vachana::Bahu) {
            let expected = self.schema.tables.get(&table_pratipadika).and_then(|info| {
                crate::morphology::MorphologyEngine::new().ok()?
                    .decline_with_gender(&info.pratipadika, info.gender, Vachana::Bahu).ok()?
                    .forms.get(&Vibhakti::Panchami).cloned()
            });
            self.warnings.push(Diagnostic::SourceNotAblative {
                word: source_table.text.clone(),
                expected,
                location: Location::tokens(source_table.span),
            }.labelled());
        }
        for join in &dql.joins {
            self.check_collection_plural(&join.table, Vibhakti::Tritiya);
        }
        self.check_outer_join_filter(dql);
        self.check_join_keys(dql);
        self.check_fan_out(dql);

        // 2. Subject-Verb Agreement check
        if let Some(verb) = &dql.verb_token {
            let col_count = dql.select.columns.len();
            let text = verb.text.as_str();
            
            let is_singular = text == "आह्रियताम्";
            let is_dual = text == "आह्रियेताम्";
            let is_plural = text == "आह्रियन्ताम्";
            
            let expected_vachana = match col_count {
                1 => Vachana::Eka,
                2 => Vachana::Dvi,
                _ => Vachana::Bahu,
            };
            
            let ok = match expected_vachana {
                Vachana::Eka => is_singular,
                Vachana::Dvi => is_dual,
                Vachana::Bahu => is_plural,
            };
            
            if !ok {
                let expected = match expected_vachana {
                    Vachana::Eka => "आह्रियताम्",
                    Vachana::Dvi => "आह्रियेताम्",
                    Vachana::Bahu => "आह्रियन्ताम्",
                };
                let verb_number = if is_singular { Some(Vachana::Eka) } else if is_dual { Some(Vachana::Dvi) } else if is_plural { Some(Vachana::Bahu) } else { None };
                self.warnings.push(Diagnostic::VerbNumber {
                    verb: text.to_string(),
                    verb_number,
                    action: VerbAction::Select,
                    count: col_count,
                    expected: expected.to_string(),
                    location: Location::tokens(verb.span),
                }.labelled());
            }
        }

        // SELECT aliases are new names introduced by the query itself,
        // so we validate that they do not collide with reserved builtin
        // function names, and then recursively validate the underlying expression.
        self.check_grouping(dql);
        self.check_aggregate_placement(dql);
        self.check_distinct_order(dql);
        for col in &dql.select.columns {
             if let Some(alias) = &col.alias {
                 self.check_name_length(alias);
                 if crate::reserved_words::is_reserved_builtin(alias) {
                     self.errors.push(Diagnostic::ReservedResultName { name: alias.clone(), location: None }.labelled());
                 }
             }
             self.visit_expression(&col.expr);
        }

        // Check Source/Joins
        self.visit_expression(&crate::ast::Expression::Identifier(dql.source.table.clone()));
        for join in &dql.joins {
             self.visit_expression(&crate::ast::Expression::Identifier(join.table.clone()));
             if let Some(cond) = &join.condition {
                  self.visit_expression(cond);
             }
        }
        
        // Where
        if let Some(w) = &dql.where_clause {
            self.visit_expression(&w.condition);
        }

        // Where SQL takes one value, a named query or embedded query gives one.
        for col in &dql.select.columns {
            self.check_value_uses(&col.expr);
        }
        for cond in dql.joins.iter().filter_map(|j| j.condition.as_ref()) {
            self.check_value_uses(cond);
        }
        if let Some(w) = &dql.where_clause {
            self.check_value_uses(&w.condition);
        }
        if let Some(h) = &dql.having {
            self.check_value_uses(&h.condition);
        }
        if let Some(o) = &dql.order_by {
            for item in &o.items {
                self.check_value_uses(&item.expr);
            }
        }
        
         // Group By
        if let Some(g) = &dql.group_by {
            g.expressions.iter().for_each(|e| self.check_not_genitive_plural(e));
            for expr in &g.expressions {
                self.visit_expression(expr);
            }
        }

        // Having: its comparisons agree like a WHERE's (an aggregate takes
        // the gender of the noun naming it: गणना … इत्यस्याः अधिका).
        if let Some(h) = &dql.having {
            self.visit_expression(&h.condition);
        }

        // Order By
        if let Some(o) = &dql.order_by {
            for item in &o.items {
                self.visit_expression(&item.expr);
            }
        }

        self.current_table_context = previous_context;
    }
    
    /// A table or named query (CTE) names a collection of rows, so wherever
    /// it stands as one (read from, joined, written to, combined) it is in
    /// the plural (owner, 2026-12-10, internal issue 0011). Its singular is
    /// one row: the genitive before a column (`पुस्तकस्य शीर्षकम्`). Returns
    /// whether the word was refused.
    fn check_collection_plural(&mut self, table: &crate::ast::Identifier, case: Vibhakti) -> bool {
        if table.text.is_empty() || table.vibhakti_form.vachana == Vachana::Bahu {
            return false;
        }
        let Some(stem) = self.collection_stem(table) else { return false };
        let gender = match self.cte_genders.get(&stem) {
            Some(g) => *g,
            None => match self.schema.tables.get(&stem) {
                Some(t) => t.gender,
                None => return false,
            },
        };
        let location = Location::tokens(table.span);
        if self.cte_numbers.get(&stem) == Some(&Vachana::Eka) {
            let plural_declaration = self.plural_declaration(&stem);
            self.errors.push(Diagnostic::ValueUsedAsCollection { word: table.text.clone(), plural_declaration, location }.labelled());
            return true;
        }
        let mut morph = crate::morphology::MorphologyEngine::new().ok();
        let mut form = |n: Vachana, c: Vibhakti| {
            morph.as_mut()
                .and_then(|m| m.decline_with_gender(&stem, gender, n).ok())
                .and_then(|t| t.forms.get(&c).cloned())
        };
        let instead = form(Vachana::Bahu, case).map(|p| if case == Vibhakti::Tritiya { format!("{} सह", p) } else { p });
        let one_row = form(Vachana::Eka, Vibhakti::Shashthi);
        // The case the word stands in: its own reading where the slot re-read
        // it, else the slot's (internal issue 0007).
        let vibhakti = if table.vibhakti_form.vibhakti == case { case } else { table.vibhakti_form.vibhakti };
        self.errors.push(Diagnostic::CollectionNotPlural {
            word: table.text.clone(),
            stem,
            vachana: table.vibhakti_form.vachana,
            vibhakti,
            instead,
            one_row,
            location,
        }.labelled());
        true
    }

    /// The stem of the table or named query a word names, if it names one.
    /// Not `Schema::resolve_pratipadika`, which also resolves column forms
    /// (`…मूल्यानि` would be the column `मूल्य`).
    fn collection_stem(&self, id: &crate::ast::Identifier) -> Option<String> {
        if self.cte_numbers.contains_key(&id.pratipadika) || self.schema.tables.contains_key(&id.pratipadika) {
            return Some(id.pratipadika.clone());
        }
        self.schema.tables.values()
            .find_map(|t| t.form_map.get(&id.text))
            .cloned()
    }

    /// `<plural nominative> … <stem> इति <gender> बहुवचनम्`, the plural
    /// declaration of a declared CTE, or nothing when it cannot be declined.
    fn plural_declaration(&self, stem: &str) -> Option<String> {
        let gender = self.cte_genders.get(stem).copied()?;
        crate::morphology::MorphologyEngine::new()
            .ok()
            .and_then(|mut m| m.decline_with_gender(stem, gender, Vachana::Bahu).ok())
            .and_then(|t| t.forms.get(&Vibhakti::Prathama).cloned())
            .map(|p| format!("{} … {} इति {} बहुवचनम्", p, stem, crate::diagnostics::gender_term(gender)))
    }

    /// Why a query may give more than one value, or `None` when it certainly
    /// gives at most one: one column, and at most one row, because every
    /// selected item is an aggregate with no grouping (`मूल्यस्य माध्यम्`), or
    /// the query is limited to one row. Conservative: a query that happens to
    /// give one row on some data is still refused. Used where SQL takes a
    /// single value (`(SELECT …)` in a comparison or a computation), which
    /// SQLite answers with the first row when there are several.
    fn single_value_problem(dql: &DqlStatement) -> Option<String> {
        fn aggregate_only(expr: &Expression) -> bool {
            match expr {
                Expression::Aggregate { .. } | Expression::Literal(_) => true,
                Expression::BinaryOp { left, right, .. } => aggregate_only(left) && aggregate_only(right),
                Expression::Cast { expr, .. } => aggregate_only(expr),
                Expression::FunctionCall { args, window: None, .. } => {
                    !args.is_empty() && args.iter().all(aggregate_only)
                }
                _ => false,
            }
        }
        let columns = dql.select.columns.len();
        if columns != 1 {
            return Some(format!("selects {} columns, and a value is one", columns));
        }
        let one_row_limit = dql.limit.as_ref().map_or(false, |l| {
            l.offset.is_none() && matches!(l.count.as_ref(), Expression::Literal(crate::ast::Literal::Number(n)) if n == "1" || n == "१")
        });
        if one_row_limit {
            return None;
        }
        if dql.group_by.is_some() {
            return Some("is grouped, so it gives a row per group".to_string());
        }
        if !aggregate_only(&dql.select.columns[0].expr) {
            return Some("gives a row for each row it reads (a value is an aggregate over them, such as `… माध्यम्`, or a query limited to one row)".to_string());
        }
        None
    }

    /// Where SQL takes one value (a comparison, a computation, a selected
    /// item, a value written), a named query stands only if it is declared
    /// singular, and an embedded query only if it gives one value. A table or
    /// a plural named query is a collection, not a value. Membership
    /// (`IN`) and existence (`EXISTS`) take rows, and are left alone.
    fn check_value_uses(&mut self, expr: &Expression) {
        match expr {
            Expression::Identifier(id) => {
                // The parser marks every operand a column; a table or named
                // query is told by its stem. A column is always singular, so
                // a word of a table's stem is that table only in the plural.
                if self.external_values.iter().any(|v| v == &id.text || v == &id.pratipadika) {
                    return;
                }
                let Some(stem) = self.collection_stem(id) else { return };
                match self.cte_numbers.get(&stem) {
                    Some(Vachana::Eka) => {}
                    Some(_) => {
                        let gender = self.cte_genders.get(&stem).copied();
                        let singular = crate::morphology::MorphologyEngine::new().ok()
                            .zip(gender)
                            .and_then(|(mut m, g)| m.decline_with_gender(&stem, g, Vachana::Eka).ok())
                            .and_then(|t| t.forms.get(&Vibhakti::Prathama).cloned());
                        let gender_word = match gender {
                            Some(Linga::Masculine) => "पुंलिङ्गम्",
                            Some(Linga::Feminine) => "स्त्रीलिङ्गम्",
                            _ => "नपुंसकलिङ्गम्",
                        };
                        self.errors.push(format!(
                            "Grammar error: `{}` is a collection of rows (a named query declared plural), not a value; a named query used as a value names one value and is declared singular{}, with a query that gives one (an aggregate such as `… माध्यम्`, or one row)",
                            id.text,
                            singular.map(|g| format!(" (`{} … {} इति {} एकवचनम्`)", g, stem, gender_word)).unwrap_or_default()
                        ));
                    }
                    None if self.schema.tables.contains_key(&stem) && id.vibhakti_form.vachana == Vachana::Bahu => {
                        self.errors.push(format!(
                            "Grammar error: `{}` is a table, a collection of rows, not a value; to compare with one value from it, name that value in a named query declared singular",
                            id.text
                        ));
                    }
                    None => {}
                }
            }
            Expression::Subquery(dql) => {
                if let Some(why) = Self::single_value_problem(dql) {
                    self.errors.push(format!(
                        "Grammar error: a query used as a value must give one value, but this one {}",
                        why
                    ));
                }
            }
            Expression::BinaryOp { left, op, right } | Expression::SanskritComparison { left, op, right, .. } => {
                self.check_value_uses(left);
                if !matches!(op, crate::ast::BinaryOperator::In | crate::ast::BinaryOperator::NotIn) {
                    self.check_value_uses(right);
                }
            }
            Expression::LogicalOp { left, right, .. } => {
                self.check_value_uses(left);
                self.check_value_uses(right);
            }
            Expression::Case { cases } => {
                for arm in cases {
                    if let Some(c) = &arm.condition {
                        self.check_value_uses(c);
                    }
                    self.check_value_uses(&arm.result);
                }
            }
            Expression::FunctionCall { args, .. } => {
                for a in args {
                    self.check_value_uses(a);
                }
            }
            Expression::Aggregate { expr, .. } | Expression::Cast { expr, .. } => self.check_value_uses(expr),
            Expression::Between { expr, low, high, .. } => {
                self.check_value_uses(expr);
                self.check_value_uses(low);
                self.check_value_uses(high);
            }
            Expression::NamedArg { value, .. } => self.check_value_uses(value),
            Expression::FieldAccess { .. }
            | Expression::Literal(_)
            | Expression::Wildcard
            | Expression::SetOp(_)
            | Expression::Exists { .. } => {}
        }
    }

    /// `ऋणात्मक` agrees with its column in gender and case. The column's word
    /// says which cases it can be, since `मूल्यम्` is nominative or accusative.
    fn check_negative_agreement(&mut self, word: &crate::ast::Identifier, value: &Expression) {
        let (noun, table) = match value {
            Expression::Identifier(id) => (id, None),
            Expression::FieldAccess { object, field } => match &**object {
                Expression::Identifier(o) => (field, Some(if o.pratipadika.is_empty() { o.text.clone() } else { o.pratipadika.clone() })),
                _ => return,
            },
            _ => return,
        };
        let (Some(gender), _) = self.get_expr_gender_and_vachana(value) else { return };
        let contexts = [table.as_deref(), self.current_scope.as_deref(), self.current_table_context.as_deref(), None];
        use Vibhakti::*;
        let expected: Vec<String> = [Prathama, Dvitiya, Tritiya, Chaturthi, Panchami, Shashthi, Saptami]
            .into_iter()
            .filter(|&case| {
                let form = contexts.iter().find_map(|c| self.schema.column_case_form(&noun.text, *c, case));
                form.as_deref() == Some(noun.text.as_str())
            })
            .filter_map(|case| crate::morphology::negative_word(gender, Vachana::Eka, case))
            .collect();
        if !expected.is_empty() && !expected.contains(&word.text) {
            self.warnings.push(Diagnostic::NegativeAgreement {
                word: word.text.clone(),
                noun: noun.text.clone(),
                expected: expected[0].clone(),
                location: Location::tokens(word.span),
            }.labelled());
        }
    }

    fn get_expr_gender_and_vachana(&self, expr: &Expression) -> (Option<Linga>, Option<Vachana>) {
        match expr {
            Expression::Identifier(id) => {
                let mut gender = None;
                let mut vachana = None;
                if let Some(scope) = self.current_scope.as_deref() {
                    gender = self.schema.get_column_gender(&id.text, Some(scope));
                    vachana = self.schema.get_column_vachana(&id.text, Some(scope));
                }
                if gender.is_none() {
                    if let Some(context) = self.current_table_context.as_deref() {
                        gender = self.schema.get_column_gender(&id.text, Some(context));
                        vachana = self.schema.get_column_vachana(&id.text, Some(context));
                    }
                }
                if gender.is_none() {
                    gender = self.schema.get_column_gender(&id.text, None);
                    vachana = self.schema.get_column_vachana(&id.text, None);
                }
                (gender, vachana)
            }
            Expression::FieldAccess { object, field } => {
                let table_context = if let Expression::Identifier(obj_id) = &**object {
                    let pratipadika = if obj_id.pratipadika.is_empty() {
                        &obj_id.text
                    } else {
                        &obj_id.pratipadika
                    };
                    Some(pratipadika.as_str())
                } else {
                    None
                };
                (
                    self.schema.get_column_gender(&field.text, table_context),
                    self.schema.get_column_vachana(&field.text, table_context),
                )
            }
            // An aggregate or function is named by a noun, and has that
            // noun's gender: योगः (SUM) is masculine, गणना (COUNT) feminine,
            // माध्यम् / महत्तमम् / लघुतमम् neuter - so `मूल्यस्य योगः … अधिकः`.
            Expression::Aggregate { func, .. } => {
                let gender = match func {
                    crate::ast::AggFunc::Sum => Linga::Masculine,
                    crate::ast::AggFunc::Count => Linga::Feminine,
                    crate::ast::AggFunc::Avg | crate::ast::AggFunc::Max | crate::ast::AggFunc::Min => Linga::Neuter,
                };
                (Some(gender), Some(Vachana::Eka))
            }
            // `ऋणात्मक` is a prefix, and leaves its value's gender and number.
            Expression::FunctionCall { name, args, .. } if name == "ऋणात्मक" && args.len() == 1 => {
                self.get_expr_gender_and_vachana(&args[0])
            }
            Expression::FunctionCall { name, args, .. } => {
                let gender = match name.trim() {
                    "महावर्णरूपम्" | "UPPER" | "लघुवर्णरूपम्" | "LOWER" | "संयोजनम्" | "CONCAT" | "अवशिष्टम्" | "MOD" | "AVG" | "MAX" | "MIN" => Some(Linga::Neuter),
                    "खण्डः" | "SUBSTR" | "विकल्पः" | "COALESCE" | "आयामः" | "आयामाः" | "LENGTH" | "SUM" | "NTILE" => {
                        Some(Linga::Masculine)
                    }
                    "COUNT" | "RANK" | "DENSE_RANK" | "ROW_NUMBER" => Some(Linga::Feminine),
                    // Date parts: वर्षम्, दिनम्, क्षणम् neuter; मासः, निमेषः,
                    // वारः masculine; होरा feminine.
                    "YEAR" | "DAY" | "SECOND" => Some(Linga::Neuter),
                    "MONTH" | "MINUTE" | "DAYNAME" => Some(Linga::Masculine),
                    "HOUR" => Some(Linga::Feminine),
                    // The previous / next row's value has the column's gender.
                    "LAG" | "LEAD" => return args.first().map(|a| self.get_expr_gender_and_vachana(a)).unwrap_or((None, None)),
                    // A pure function has the gender it was declared with;
                    // any other word's is unknown, never guessed.
                    other => self.schema.udf_genders.get(other).copied(),
                };
                (gender, Some(Vachana::Eka))
            }
            // Arithmetic is named by its result noun: योगः masculine,
            // गुणनम् / अवशिष्टम् / लब्धम् neuter.
            Expression::BinaryOp { op, .. } => match op {
                crate::ast::BinaryOperator::Add => (Some(Linga::Masculine), Some(Vachana::Eka)),
                crate::ast::BinaryOperator::Multiply
                | crate::ast::BinaryOperator::Subtract
                | crate::ast::BinaryOperator::Divide => (Some(Linga::Neuter), Some(Vachana::Eka)),
                _ => (None, None),
            },
            Expression::Literal(crate::ast::Literal::Number(_)) => (Some(Linga::Neuter), Some(Vachana::Eka)),
            Expression::Literal(crate::ast::Literal::String(_)) => (Some(Linga::Neuter), Some(Vachana::Eka)),
            _ => (None, None),
        }
    }

    fn get_expr_sql_type(&self, expr: &Expression) -> Option<String> {
        match expr {
            Expression::Identifier(id) => {
                if let Some(scope) = self.current_scope.as_deref() {
                    if let Some((_, sql_type, _)) = self.schema.resolve_column(&id.text, Some(scope)) {
                        return Some(sql_type.to_string());
                    }
                }
                if let Some(context) = self.current_table_context.as_deref() {
                    if let Some((_, sql_type, _)) = self.schema.resolve_column(&id.text, Some(context)) {
                        return Some(sql_type.to_string());
                    }
                }
                self.schema
                    .resolve_column(&id.text, None)
                    .map(|(_, sql_type, _)| sql_type.to_string())
            }
            Expression::FieldAccess { object, field } => {
                let table_context = if let Expression::Identifier(obj_id) = &**object {
                    let pratipadika = if obj_id.pratipadika.is_empty() {
                        &obj_id.text
                    } else {
                        &obj_id.pratipadika
                    };
                    Some(pratipadika.as_str())
                } else {
                    None
                };
                self.schema
                    .resolve_column(&field.text, table_context)
                    .map(|(_, sql_type, _)| sql_type.to_string())
            }
            _ => None,
        }
    }

    // -----------------------------------------------------------------
    // Kinds of value (internal issues 0020, 0030): a comparison, a range,
    // arithmetic, a pattern, a written value and a combined column each
    // take values of one kind. A value whose kind is unknown is not judged.
    // -----------------------------------------------------------------

    fn value_kind(&mut self, expr: &Expression) -> Option<ValueKind> {
        use crate::ast::{AggFunc, BinaryOperator as B, Literal};
        match expr {
            Expression::Identifier(_) | Expression::FieldAccess { .. } => {
                self.get_expr_sql_type(expr).and_then(|t| ValueKind::of_sql_type(&t))
            }
            Expression::Literal(Literal::Number(_)) => Some(ValueKind::Number),
            Expression::Literal(Literal::String(_)) => Some(ValueKind::Text),
            Expression::BinaryOp { op: B::Add | B::Subtract | B::Multiply | B::Divide, .. } => Some(ValueKind::Number),
            Expression::Aggregate { func, expr: inner, .. } => match func {
                AggFunc::Count | AggFunc::Sum | AggFunc::Avg => Some(ValueKind::Number),
                AggFunc::Max | AggFunc::Min => self.value_kind(inner),
            },
            Expression::Cast { data_type, .. } => ValueKind::of_sql_type(&data_type.to_string()),
            Expression::Subquery(_) => self
                .infer_query_columns(expr)
                .filter(|cols| cols.len() == 1)
                .and_then(|cols| cols[0].2.clone())
                .and_then(|t| ValueKind::of_sql_type(&t)),
            _ => None,
        }
    }

    /// The expression as the writer wrote it, for a message.
    fn shown(expr: &Expression) -> String {
        use crate::ast::Literal;
        match expr {
            Expression::Identifier(id) => id.text.clone(),
            Expression::FieldAccess { object, field } => format!("{} {}", Self::shown(object), field.text),
            Expression::Literal(Literal::Number(n)) => n.clone(),
            Expression::Literal(Literal::String(t)) => format!("\"{}\"", t),
            Expression::Aggregate { .. } | Expression::BinaryOp { .. } => "this value".to_string(),
            _ => "this value".to_string(),
        }
    }

    fn expr_location(expr: &Expression) -> Option<Location> {
        match expr {
            Expression::Identifier(id) => Location::tokens(id.span),
            Expression::FieldAccess { field, object } => {
                Location::tokens(field.span).or_else(|| Self::expr_location(object))
            }
            _ => None,
        }
    }

    /// The items of a `च` chain: an IN list, an insert's values, an
    /// update's changes.
    fn and_items(expr: &Expression) -> Vec<&Expression> {
        match expr {
            Expression::LogicalOp { left, op: crate::ast::LogicalOperator::And, right } => {
                let mut items = Self::and_items(left);
                items.extend(Self::and_items(right));
                items
            }
            other => vec![other],
        }
    }

    /// `YYYY-MM-DD`, optionally with a time `HH:MM` or `HH:MM:SS`.
    fn is_date_constant(text: &str) -> bool {
        let (date, time) = match text.split_once([' ', 'T']) {
            Some((d, t)) => (d, Some(t)),
            None => (text, None),
        };
        let parts: Vec<&str> = date.split('-').collect();
        if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
            return false;
        }
        if !parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) {
            return false;
        }
        let (y, m, d): (u32, u32, u32) = (parts[0].parse().unwrap(), parts[1].parse().unwrap(), parts[2].parse().unwrap());
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let days = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return false,
        };
        if d == 0 || d > days {
            return false;
        }
        match time {
            None => true,
            Some(t) => {
                let tp: Vec<&str> = t.split(':').collect();
                (tp.len() == 2 || tp.len() == 3)
                    && tp.iter().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_digit()))
                    && tp[0].parse::<u32>().unwrap() < 24
                    && tp[1].parse::<u32>().unwrap() < 60
                    && tp.get(2).map_or(true, |s| s.parse::<u32>().unwrap() < 60)
            }
        }
    }

    /// A day-month-year date (`15-06-2023`, `15/06/2023`, `15.06.2023`) as
    /// year-month-day, when it is one.
    fn day_month_year_as_iso(text: &str) -> Option<String> {
        let parts: Vec<&str> = text.split(['-', '/', '.']).collect();
        if parts.len() == 3 && parts[0].len() <= 2 && parts[1].len() <= 2 && parts[2].len() == 4 {
            let iso = format!("{}-{:0>2}-{:0>2}", parts[2], parts[1], parts[0]);
            if Self::is_date_constant(&iso) {
                return Some(iso);
            }
        }
        None
    }

    fn check_date_constant(&mut self, text: &str, location: Option<Location>) {
        if !Self::is_date_constant(text) {
            self.warnings.push(Diagnostic::DateConstantForm {
                text: text.to_string(),
                instead: Self::day_month_year_as_iso(text),
                location,
            }.labelled());
        }
    }

    /// Two values meet; they are of one kind, or a date meets a constant
    /// written as text, which must then be a date.
    fn check_kinds_meet(&mut self, a: &Expression, a_kind: ValueKind, b: &Expression, b_kind: Option<ValueKind>, meeting: KindMeeting) {
        use crate::ast::Literal;
        let Some(b_kind) = b_kind else { return };
        if a_kind == ValueKind::Boolean || b_kind == ValueKind::Boolean || a_kind == b_kind {
            return;
        }
        let location = Self::expr_location(a).or_else(|| Self::expr_location(b));
        match (a_kind, b_kind, b) {
            (ValueKind::Date, ValueKind::Text, Expression::Literal(Literal::String(t))) => {
                self.check_date_constant(t, location);
                return;
            }
            _ => {}
        }
        if let (ValueKind::Text, ValueKind::Date, Expression::Literal(Literal::String(t))) = (a_kind, b_kind, a) {
            self.check_date_constant(t, location);
            return;
        }
        self.warnings.push(Diagnostic::ValueKinds {
            first: Self::shown(a),
            first_kind: a_kind,
            second: Self::shown(b),
            second_kind: b_kind,
            meeting,
            location,
        }.labelled());
    }

    fn check_comparison_kinds(&mut self, left: &Expression, op: &crate::ast::BinaryOperator, right: &Expression) {
        use crate::ast::BinaryOperator as B;
        let Some(left_kind) = self.value_kind(left) else { return };
        if matches!(op, B::Like | B::NotLike | B::Regexp) {
            if left_kind != ValueKind::Text && left_kind != ValueKind::Boolean {
                self.warnings.push(Diagnostic::ValueKinds {
                    first: Self::shown(left),
                    first_kind: left_kind,
                    second: String::new(),
                    second_kind: ValueKind::Text,
                    meeting: KindMeeting::Pattern,
                    location: Self::expr_location(left),
                }.labelled());
            }
            return;
        }
        if matches!(op, B::Equal | B::NotEqual) && left_kind == ValueKind::Text {
            if let Expression::Literal(crate::ast::Literal::String(t)) = right {
                if t.contains('%') {
                    self.warnings.push(Diagnostic::PatternWithEquals {
                        text: t.clone(),
                        location: Self::expr_location(left),
                    }.labelled());
                }
            }
        }
        let items: Vec<&Expression> = if matches!(op, B::In | B::NotIn) { Self::and_items(right) } else { vec![right] };
        for item in items {
            let kind = self.value_kind(item);
            self.check_kinds_meet(left, left_kind, item, kind, KindMeeting::Compare);
        }
    }

    /// An insert's values and an update's changes: each value is of its
    /// column's kind.
    fn check_assignment_kinds(&mut self, table: &crate::ast::Identifier, assignments: &Expression) {
        let context = self.schema.resolve_pratipadika(&table.text).unwrap_or(&table.text).to_string();
        let previous = self.current_table_context.replace(context);
        for item in Self::and_items(assignments) {
            if let Expression::BinaryOp { left, op: crate::ast::BinaryOperator::Equal, right } = item {
                if matches!(**right, Expression::Literal(crate::ast::Literal::Null)) {
                    continue;
                }
                if let Some(column_kind) = self.value_kind(left) {
                    let value_kind = self.value_kind(right);
                    self.check_kinds_meet(left, column_kind, right, value_kind, KindMeeting::Assign);
                }
            }
        }
        self.current_table_context = previous;
    }

    /// A number constant's value: Devanāgarī or Latin digits, a sign, a point.
    fn number_value(text: &str) -> Option<f64> {
        let latin: String = text.chars().map(|c| match c {
            '०'..='९' => char::from(b'0' + (c as u32 - '०' as u32) as u8),
            other => other,
        }).collect();
        latin.parse().ok()
    }

    /// A range's bounds, when both are constants, run from smaller to larger.
    fn check_range_bounds(&mut self, expr: &Expression, low: &Expression, high: &Expression) {
        use crate::ast::Literal;
        let reversed = match (low, high) {
            (Expression::Literal(Literal::Number(a)), Expression::Literal(Literal::Number(b))) => {
                matches!((Self::number_value(a), Self::number_value(b)), (Some(x), Some(y)) if x > y)
            }
            (Expression::Literal(Literal::String(a)), Expression::Literal(Literal::String(b))) => {
                Self::is_date_constant(a) && Self::is_date_constant(b) && a > b
            }
            _ => false,
        };
        if reversed {
            self.warnings.push(Diagnostic::RangeReversed {
                low: Self::shown(low),
                high: Self::shown(high),
                location: Self::expr_location(expr),
            }.labelled());
        }
    }

    /// The tables a query reads whose rows may be missing: the joined table
    /// of a left join, the source of a right join, both of a full join.
    /// The columns of the tables the query reads whose gender and number
    /// agree with the comparison adjective `adj` as written, named as the
    /// query would name them: alone for one table, else with the table's
    /// genitive. At most six; none when the form is no comparison adjective.
    fn columns_agreeing_with(&self, adj: &str) -> Vec<String> {
        let forms = adjective_agreements(adj);
        if forms.is_empty() {
            return Vec::new();
        }
        let Ok(mut m) = crate::morphology::MorphologyEngine::new() else { return Vec::new() };
        let qualify = self.statement_tables.len() > 1;
        let mut out = Vec::new();
        for stem in &self.statement_tables {
            let Some(info) = self.schema.tables.get(stem) else { continue };
            let genitive = if qualify {
                match m.decline_with_gender(&info.pratipadika, info.gender, Vachana::Eka).ok()
                    .and_then(|t| t.forms.get(&Vibhakti::Shashthi).cloned()) {
                    Some(g) => Some(g),
                    None => continue,
                }
            } else {
                None
            };
            let mut columns: Vec<&crate::schema::ColumnInfo> = info.fields.values()
                .filter(|c| forms.contains(&(c.gender, c.vachana.unwrap_or(Vachana::Eka))))
                .collect();
            columns.sort_by(|a, b| a.sql_name.cmp(&b.sql_name));
            columns.dedup_by(|a, b| a.sql_name == b.sql_name);
            for c in columns {
                let Some(word) = m.decline_with_gender(&c.pratipadika, c.gender, c.vachana.unwrap_or(Vachana::Eka)).ok()
                    .and_then(|t| t.forms.get(&Vibhakti::Prathama).cloned()) else { continue };
                out.push(match &genitive {
                    Some(g) => format!("{} {}", g, word),
                    None => word,
                });
            }
        }
        out.truncate(6);
        out
    }

    /// The table (stem) and column of a qualified attribute (`पुस्तकस्य
    /// लेखकसङ्ख्या`), when the table is declared and has it.
    fn qualified_column(&self, expr: &Expression) -> Option<(String, crate::schema::ColumnInfo)> {
        let Expression::FieldAccess { object, field } = expr else { return None };
        let Expression::Identifier(t) = &**object else { return None };
        let table = self.schema.resolve_pratipadika(&t.text).unwrap_or(&t.pratipadika).to_string();
        let info = self.schema.tables.get(&table)?;
        let (sql_name, _, owner) = self.schema.resolve_column(&field.text, Some(&table))
            .or_else(|| self.schema.resolve_column(&field.pratipadika, Some(&table)))?;
        if owner != table {
            return None;
        }
        let column = info.fields.values().find(|c| c.sql_name == sql_name)?.clone();
        Some((table, column))
    }

    /// The equalities of each join's rule between two qualified attributes,
    /// as ((table, column, is key), (table, column, is key), the left side).
    fn join_key_pairs<'e>(&self, join: &'e crate::ast::JoinClause) -> Vec<((String, crate::schema::ColumnInfo, bool), (String, crate::schema::ColumnInfo, bool), &'e Expression)> {
        let Some(condition) = &join.condition else { return Vec::new() };
        let is_key = |t: &str, c: &crate::schema::ColumnInfo| {
            self.schema.tables.get(t).and_then(|i| i.primary_key_sql_name.as_deref()) == Some(c.sql_name.as_str())
        };
        Self::and_items(condition)
            .into_iter()
            .filter_map(|item| match item {
                Expression::SanskritComparison { left, right, op: crate::ast::BinaryOperator::Equal, .. } => {
                    let (lt, lc) = self.qualified_column(left)?;
                    let (rt, rc) = self.qualified_column(right)?;
                    let (lk, rk) = (is_key(&lt, &lc), is_key(&rt, &rc));
                    Some(((lt, lc, lk), (rt, rc, rk), &**left))
                }
                _ => None,
            })
            .collect()
    }

    /// A join rule pairs a table's key with an attribute that refers to that
    /// table: one whose stem begins with another table's (`प्रकाशकसङ्ख्या`
    /// with `लेखकस्य सङ्ख्या`), or that is declared tied to another, pairs
    /// rows that do not belong together (0032). The longest table stem that
    /// begins the attribute's stem is the table it names.
    fn check_join_keys(&mut self, dql: &DqlStatement) {
        let mut stems: Vec<&str> = self.schema.tables.keys().map(String::as_str).collect();
        stems.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
        let mut found = Vec::new();
        for join in &dql.joins {
            for (a, b, left) in self.join_key_pairs(join) {
                for ((kt, kc, k_is_key), (rt, rc, r_is_key), reference_is_left) in [(&a, &b, false), (&b, &a, true)].map(|(x, y, l)| (x.clone(), y.clone(), l)) {
                    if !k_is_key || r_is_key || kt == rt {
                        continue;
                    }
                    let names = self.schema.references.get(&(rt.clone(), rc.sql_name.clone())).cloned()
                        .or_else(|| stems.iter().find(|s| rc.pratipadika.starts_with(**s)).map(|s| s.to_string()));
                    let Some(names) = names else { continue };
                    if names == kt {
                        continue;
                    }
                    let shown = |t: &str, c: &crate::schema::ColumnInfo| {
                        let mut m = crate::morphology::MorphologyEngine::new().ok();
                        let mut form = |stem: &str, g, v, case| m.as_mut()?.decline_with_gender(stem, g, v).ok()?.forms.get(&case).cloned();
                        let info = self.schema.tables.get(t)?;
                        let g = form(&info.pratipadika, info.gender, Vachana::Eka, Vibhakti::Shashthi)?;
                        let n = form(&c.pratipadika, c.gender, c.vachana.unwrap_or(Vachana::Eka), Vibhakti::Prathama)?;
                        Some(format!("{} {}", g, n))
                    };
                    let attribute = shown(&rt, &rc).unwrap_or_else(|| rc.pratipadika.clone());
                    let key = shown(&kt, &kc).unwrap_or_else(|| kc.pratipadika.clone());
                    let location = if reference_is_left { Self::expr_location(left) } else { None }.or_else(|| Self::expr_location(left));
                    found.push(Diagnostic::JoinKeyOfOtherTable { attribute, names, key, key_table: kt.clone(), location });
                }
            }
        }
        for d in found {
            self.warnings.push(d.labelled());
        }
    }

    /// A join whose rule pairs the source's key with an attribute of the
    /// joined table that is not its key gives each source row once for every
    /// joined row; a sum, average or count of a source attribute then counts
    /// it that many times (0026). A lookup (the source's reference to the
    /// joined table's key) repeats nothing, nor do `लघुतमम्`, `महत्तमम्` and a
    /// distinct count.
    fn check_fan_out(&mut self, dql: &DqlStatement) {
        let source = self.schema.resolve_pratipadika(&dql.source.table.text)
            .unwrap_or(&dql.source.table.pratipadika)
            .to_string();
        let mut multiplied_by = None;
        for join in &dql.joins {
            for (a, b, _) in self.join_key_pairs(join) {
                for (s, j) in [(&a, &b), (&b, &a)] {
                    if s.0 == source && s.2 && j.0 != source && !j.2 {
                        multiplied_by = Some(j.0.clone());
                    }
                }
            }
        }
        let Some(joined) = multiplied_by else { return };
        let mut items: Vec<&Expression> = dql.select.columns.iter().map(|c| &c.expr).collect();
        if let Some(h) = &dql.having {
            items.push(&h.condition);
        }
        if let Some(o) = &dql.order_by {
            items.extend(o.items.iter().map(|i| &*i.expr));
        }
        let mut found = None;
        for item in items {
            Self::visit_aggregates(item, &mut |agg| {
                if found.is_some() {
                    return;
                }
                let Expression::Aggregate { expr, func, distinct, .. } = agg else { return };
                if *distinct || !matches!(func, crate::ast::AggFunc::Sum | crate::ast::AggFunc::Avg | crate::ast::AggFunc::Count) {
                    return;
                }
                if matches!(**expr, Expression::Wildcard) {
                    return;
                }
                let mut tables = Vec::new();
                Self::qualifier_tables(expr, &mut tables);
                let tables: Vec<String> = tables.into_iter()
                    .map(|t| self.schema.resolve_pratipadika(&t).map(str::to_string).unwrap_or(t))
                    .collect();
                if !tables.is_empty() && tables.iter().all(|t| *t == source) {
                    let word = match func {
                        crate::ast::AggFunc::Sum => "योगः",
                        crate::ast::AggFunc::Avg => "माध्यम्",
                        _ => "गणना",
                    };
                    found = Some((format!("{} {}", Self::shown(expr), word), Self::expr_location(expr)));
                }
            });
        }
        if let Some((aggregate, location)) = found {
            self.warnings.push(Diagnostic::FanOutAggregate { aggregate, source, joined, location }.labelled());
        }
    }

    /// Calls `f` on every aggregate in `expr`, not inside a subquery.
    fn visit_aggregates<'e>(expr: &'e Expression, f: &mut dyn FnMut(&'e Expression)) {
        match expr {
            Expression::Aggregate { .. } => f(expr),
            Expression::Subquery(_) => {}
            Expression::BinaryOp { left, right, .. }
            | Expression::LogicalOp { left, right, .. }
            | Expression::SanskritComparison { left, right, .. } => {
                Self::visit_aggregates(left, f);
                Self::visit_aggregates(right, f);
            }
            Expression::Cast { expr, .. } => Self::visit_aggregates(expr, f),
            Expression::FunctionCall { args, .. } => args.iter().for_each(|a| Self::visit_aggregates(a, f)),
            _ => {}
        }
    }

    /// The qualifiers (table words) of the attributes in `expr`; a bare
    /// attribute adds nothing.
    fn qualifier_tables(expr: &Expression, out: &mut Vec<String>) {
        match expr {
            Expression::FieldAccess { object, .. } => {
                if let Expression::Identifier(t) = &**object {
                    out.push(t.text.clone());
                }
            }
            Expression::BinaryOp { left, right, .. } => {
                Self::qualifier_tables(left, out);
                Self::qualifier_tables(right, out);
            }
            Expression::Cast { expr, .. } => Self::qualifier_tables(expr, out),
            Expression::FunctionCall { args, .. } => args.iter().for_each(|a| Self::qualifier_tables(a, out)),
            _ => {}
        }
    }

    fn optional_tables(dql: &DqlStatement) -> Vec<(String, &'static str)> {
        use crate::ast::JoinType;
        let mut out = Vec::new();
        for join in &dql.joins {
            match join.join_type {
                Some(JoinType::Left) => out.push((join.table.pratipadika.clone(), "वाममेलनेन")),
                Some(JoinType::Right) => out.push((dql.source.table.pratipadika.clone(), "दक्षिणमेलनेन")),
                Some(JoinType::Full) => {
                    out.push((join.table.pratipadika.clone(), "पूर्णमेलनेन"));
                    out.push((dql.source.table.pratipadika.clone(), "पूर्णमेलनेन"));
                }
                _ => {}
            }
        }
        out
    }

    /// A test in the rule (WHERE) on an attribute of an outer join's optional
    /// side keeps only the matched rows, which undoes the outer join (0025).
    /// An emptiness test (`रिक्त-`) is what such a rule usually means, and is
    /// kept; so is any test inside a `वा` list, which may keep the others.
    fn check_outer_join_filter(&mut self, dql: &DqlStatement) {
        let optional = Self::optional_tables(dql);
        let Some(where_clause) = &dql.where_clause else { return };
        if optional.is_empty() {
            return;
        }
        for item in Self::and_items(&where_clause.condition) {
            let attribute = match item {
                Expression::SanskritComparison { left, adjective, .. } => {
                    if adjective.as_ref().is_some_and(|a| a.text.starts_with("रिक्त")) {
                        continue;
                    }
                    &**left
                }
                Expression::Between { expr, .. } => &**expr,
                _ => continue,
            };
            let owner = match attribute {
                Expression::FieldAccess { object, .. } => match &**object {
                    Expression::Identifier(t) => Some(self.schema.resolve_pratipadika(&t.text).unwrap_or(&t.pratipadika).to_string()),
                    _ => None,
                },
                _ => None,
            };
            if let Some(owner) = owner {
                if let Some((_, join_word)) = optional.iter().find(|(t, _)| *t == owner) {
                    self.warnings.push(Diagnostic::OuterJoinUndone {
                        attribute: Self::shown(attribute),
                        join_word: join_word.to_string(),
                        location: Self::expr_location(attribute),
                    }.labelled());
                }
            }
        }
    }

    fn count_in_list_items(expr: &Expression) -> usize {
        match expr {
            Expression::LogicalOp { left, op: crate::ast::LogicalOperator::And, right } => {
                Self::count_in_list_items(left) + Self::count_in_list_items(right)
            }
            _ => 1,
        }
    }

    fn pronoun_matches(p: &str, gender: Linga, vachana: Vachana) -> bool {
        match gender {
            Linga::Masculine | Linga::Neuter => match vachana {
                Vachana::Eka => p == "इत्यनेन" || p == "इत्यस्मात्",
                Vachana::Dvi => p == "इत्याभ्याम्",
                Vachana::Bahu => p == "इत्येभिः" || p == "इत्येभ्यः",
            },
            Linga::Feminine => match vachana {
                Vachana::Eka => p == "इत्यनया" || p == "इत्यस्याः",
                Vachana::Dvi => p == "इत्याभ्याम्",
                Vachana::Bahu => p == "इत्याभिः" || p == "इत्याभ्यः",
            },
        }
    }
    
    /// In a grouped query (`… इति समूहेन`, or any aggregate), each value read
    /// once per group (the select list, the group filter, the order, a
    /// window over the groups) is an aggregate, a constant, or made of
    /// grouped columns: SQLite returned one arbitrary row's value per group,
    /// PostgreSQL refuses it.
    fn check_grouping(&mut self, dql: &DqlStatement) {
        let grouped: &[Expression] = dql.group_by.as_ref().map_or(&[], |g| g.expressions.as_slice());
        let per_group: Vec<&Expression> = dql.select.columns.iter().map(|c| &c.expr)
            .chain(dql.having.iter().map(|h| &*h.condition))
            .chain(dql.order_by.iter().flat_map(|o| o.items.iter().map(|i| &*i.expr)))
            .collect();
        let aggregated = per_group.iter().any(|e| Self::has_group_aggregate(e));
        if grouped.is_empty() && !aggregated {
            return;
        }
        let mut keys: Vec<String> = dql.select.columns.iter().filter_map(|c| c.alias.clone()).collect();
        let mut reads = Vec::new();
        for g in grouped {
            self.column_reads(g, &mut reads);
        }
        keys.extend(reads.drain(..).flat_map(|(_, names)| names));
        for e in &per_group {
            self.column_reads(e, &mut reads);
        }
        let mut reported: Vec<String> = Vec::new();
        for (word, names) in reads {
            if names.iter().any(|n| keys.contains(n)) || reported.contains(&word) {
                continue;
            }
            self.warnings.push(format!(
                "Grammar error: `{}` is neither grouped (`… इति समूहेन`) nor aggregated, so each group has no one value of it: add it to the grouping or take an aggregate of it",
                word
            ));
            reported.push(word);
        }
    }

    /// An aggregate is computed per group: after the row filter and the
    /// joins, and of a group's rows, never of another aggregate.
    fn check_aggregate_placement(&mut self, dql: &DqlStatement) {
        if dql.where_clause.as_ref().map_or(false, |w| Self::has_group_aggregate(&w.condition)) {
            self.warnings.push(Self::AGGREGATE_IN_ROW_FILTER.to_string());
        }
        if dql.group_by.as_ref().map_or(false, |g| g.expressions.iter().any(Self::has_group_aggregate)) {
            self.warnings.push("Grammar error: an aggregate cannot be a grouping key (`… इति समूहेन`): the groups exist before it is computed".to_string());
        }
        if dql.joins.iter().any(|j| j.condition.as_ref().map_or(false, |c| Self::has_group_aggregate(c))) {
            self.warnings.push("Grammar error: an aggregate cannot be in a join condition (`… इति मेलनेन`): rows are joined before they are grouped; compute it in a CTE and join that".to_string());
        }
        let nested = dql.select.columns.iter().map(|c| &c.expr)
            .chain(dql.having.iter().map(|h| &*h.condition))
            .chain(dql.order_by.iter().flat_map(|o| o.items.iter().map(|i| &*i.expr)))
            .any(Self::has_nested_aggregate);
        if nested {
            self.warnings.push("Grammar error: an aggregate is taken of a group's rows, not of another aggregate; compute the inner one per group in a CTE and aggregate its column".to_string());
        }
    }

    const AGGREGATE_IN_ROW_FILTER: &'static str = "Grammar error: an aggregate is computed per group, after the row filter (`… इति नियमेन`) has run, so it cannot be in it; a condition on an aggregate is the group filter `… इति समूहनियमेन`";

    /// The expressions `expr` is made of within its own query (a subquery's
    /// are its own); a window's keys count, as they are read per row.
    fn sub_expressions(expr: &Expression) -> Vec<&Expression> {
        match expr {
            Expression::BinaryOp { left, right, .. }
            | Expression::LogicalOp { left, right, .. }
            | Expression::SanskritComparison { left, right, .. } => vec![&**left, &**right],
            Expression::Aggregate { expr, .. } | Expression::Cast { expr, .. } => vec![&**expr],
            Expression::Between { expr, low, high, .. } => vec![&**expr, &**low, &**high],
            Expression::NamedArg { value, .. } => vec![&**value],
            Expression::Case { cases } => cases.iter()
                .flat_map(|c| c.condition.iter().map(|e| &**e).chain(std::iter::once(&*c.result)))
                .collect(),
            Expression::FunctionCall { args, window, .. } => args.iter()
                .chain(window.iter().flat_map(|w| w.partition_by.iter().chain(w.order_by.iter().map(|o| &*o.expr))))
                .collect(),
            Expression::Identifier(_) | Expression::FieldAccess { .. } | Expression::Literal(_)
            | Expression::Subquery(_) | Expression::SetOp(_) | Expression::Exists { .. } | Expression::Wildcard => vec![],
        }
    }

    /// Whether `expr` holds an aggregate of its own query's groups (a
    /// windowed function is computed per row; a subquery groups its own).
    fn has_group_aggregate(expr: &Expression) -> bool {
        matches!(expr, Expression::Aggregate { .. })
            || Self::sub_expressions(expr).into_iter().any(Self::has_group_aggregate)
    }

    fn has_nested_aggregate(expr: &Expression) -> bool {
        match expr {
            Expression::Aggregate { expr, .. } => Self::has_group_aggregate(expr),
            _ => Self::sub_expressions(expr).into_iter().any(Self::has_nested_aggregate),
        }
    }

    /// The column words `expr` reads outside an aggregate, each with the
    /// names it answers to (its form, its stem, its SQL name). A word that
    /// is not a column (a parameter, a pronoun) is not read.
    fn column_reads(&self, expr: &Expression, out: &mut Vec<(String, Vec<String>)>) {
        match expr {
            Expression::Aggregate { .. } => {}
            Expression::Identifier(id) => {
                if let Some(names) = self.column_names(id, None) {
                    out.push((id.text.clone(), names));
                }
            }
            Expression::FieldAccess { object, field } => {
                let table = match &**object {
                    Expression::Identifier(t) => Some(t.text.as_str()),
                    _ => None,
                };
                if let Some(names) = self.column_names(field, table) {
                    out.push((field.text.clone(), names));
                }
            }
            Expression::Subquery(sub) | Expression::Exists { subquery: sub, .. } => self.outer_reads(sub, out),
            _ => {
                for e in Self::sub_expressions(expr) {
                    self.column_reads(e, out);
                }
            }
        }
    }

    /// The outer query's columns a correlated subquery reads: a qualified
    /// column of a table the subquery does not read itself.
    fn outer_reads(&self, sub: &DqlStatement, out: &mut Vec<(String, Vec<String>)>) {
        fn qualified<'e>(e: &'e Expression, found: &mut Vec<(&'e crate::ast::Identifier, &'e crate::ast::Identifier)>) {
            if let Expression::FieldAccess { object, field } = e {
                if let Expression::Identifier(t) = &**object {
                    found.push((t, field));
                }
            }
            for s in Validator::sub_expressions(e) {
                qualified(s, found);
            }
        }
        let own: Vec<&str> = std::iter::once(&sub.source.table)
            .chain(sub.joins.iter().map(|j| &j.table))
            .map(|t| t.pratipadika.as_str())
            .collect();
        let mut found = Vec::new();
        let exprs = sub.select.columns.iter().map(|c| &c.expr)
            .chain(sub.where_clause.iter().map(|w| &*w.condition))
            .chain(sub.having.iter().map(|h| &*h.condition))
            .chain(sub.joins.iter().filter_map(|j| j.condition.as_deref()));
        for e in exprs {
            qualified(e, &mut found);
        }
        for (table, field) in found {
            if own.contains(&table.pratipadika.as_str()) {
                continue;
            }
            if let Some(names) = self.column_names(field, Some(&table.text)) {
                out.push((field.text.clone(), names));
            }
        }
    }

    /// Distinct rows (`पुनरुक्तिम् विना`) are ordered by what they hold: an
    /// order key outside the select list has no one value per distinct row
    /// (PostgreSQL refuses it; SQLite ordered by an arbitrary row's).
    fn check_distinct_order(&mut self, dql: &DqlStatement) {
        let Some(order) = dql.order_by.as_ref().filter(|_| dql.select.distinct) else { return };
        let mut selected: Vec<String> = dql.select.columns.iter().filter_map(|c| c.alias.clone()).collect();
        let mut reads = Vec::new();
        for c in &dql.select.columns {
            self.column_reads(&c.expr, &mut reads);
        }
        selected.extend(reads.drain(..).flat_map(|(_, names)| names));
        for item in &order.items {
            self.column_reads(&item.expr, &mut reads);
        }
        if let Some((word, _)) = reads.iter().find(|(_, names)| !names.iter().any(|n| selected.contains(n))) {
            self.warnings.push(format!(
                "Grammar error: distinct rows (`पुनरुक्तिम् विना`) are ordered by the values they hold; `{}` is not selected, so it has no one value per row: select it or order by a selected value",
                word
            ));
        }
    }

    fn column_names(&self, id: &crate::ast::Identifier, table: Option<&str>) -> Option<Vec<String>> {
        let context = table.or(self.current_table_context.as_deref());
        let sql = self.schema.resolve_column(&id.text, context).map(|(c, _, _)| c.to_string());
        if sql.is_none() && id.symbol_type != crate::types::SymbolType::Column {
            return None;
        }
        Some([Some(id.text.clone()), Some(id.pratipadika.clone()), sql].into_iter().flatten().filter(|n| !n.is_empty()).collect())
    }

    /// A frame runs forward from its start to its end, and an offset counts
    /// rows: a whole number, not a column or text.
    fn check_frame(&mut self, f: &crate::ast::WindowFrame) {
        use crate::ast::FrameBound::*;
        fn rank(b: &crate::ast::FrameBound) -> u8 {
            match b { UnboundedPreceding => 0, Preceding(_) => 1, CurrentRow => 2, Following(_) => 3, UnboundedFollowing => 4 }
        }
        for b in std::iter::once(&f.start).chain(f.end.iter()) {
            if let Preceding(e) | Following(e) = b {
                let whole = matches!(&**e, Expression::Literal(crate::ast::Literal::Number(n)) if !n.contains('.'));
                if !whole {
                    self.warnings.push("Grammar error: a frame's offset (`… पूर्ववर्तितः` / `… अनुवर्तितः`) is a whole number of rows".to_string());
                }
            }
        }
        let bad_start = matches!(f.start, UnboundedFollowing);
        let bad_end = matches!(f.end, Some(UnboundedPreceding));
        let reversed = f.end.as_ref().map_or(false, |e| rank(e) < rank(&f.start)
            || (matches!(f.start, Following(_)) && !matches!(e, Following(_) | UnboundedFollowing)));
        if bad_start || bad_end || reversed {
            self.warnings.push("Grammar error: a frame runs from an earlier row to a later one (`… पूर्ववर्तितः आरभ्य वर्तमानपङ्क्तिपर्यन्तम्`); this one starts after it ends, or starts after every row".to_string());
        }
    }

    /// The tables and CTEs a statement reads, by stem.
    fn statement_tables(stmt: &Statement, out: &mut Vec<String>) {
        fn dql_tables(dql: &DqlStatement, out: &mut Vec<String>) {
            out.push(dql.source.table.pratipadika.clone());
            out.extend(dql.joins.iter().map(|j| j.table.pratipadika.clone()));
        }
        match stmt {
            Statement::Dql(dql) => dql_tables(dql, out),
            Statement::SetOp(op) => {
                for q in &op.queries {
                    if let Expression::Subquery(dql) = q { dql_tables(dql, out); }
                    if let Expression::Identifier(id) = q { out.push(id.pratipadika.clone()); }
                }
            }
            Statement::Dml(crate::ast::DmlStatement::InsertSelect { query, .. }) => dql_tables(query, out),
            _ => {}
        }
    }

    /// Clauses that compile to SQL no database accepts.
    fn check_dql_shape(&mut self, dql: &DqlStatement) {
        // A window function is computed after WHERE, GROUP BY and HAVING.
        let mut windowed = dql.where_clause.as_ref().map_or(false, |w| Self::has_window(&w.condition));
        windowed |= dql.having.as_ref().map_or(false, |h| Self::has_window(&h.condition));
        windowed |= dql.group_by.as_ref().map_or(false, |g| g.expressions.iter().any(Self::has_window));
        if windowed {
            self.warnings.push("Grammar error: a window function (`… यत्र …`) is computed after the filter, the grouping and the group filter, so it cannot be used in them; compute it in a CTE and filter that".to_string());
        }
        // LIMIT and OFFSET count rows: a whole number, or an external value
        // the application binds one to.
        if let Some(limit) = &dql.limit {
            for (what, e) in std::iter::once(("मित्या", &limit.count)).chain(limit.offset.iter().map(|o| ("अपसारेण", o))) {
                let whole = matches!(&**e, Expression::Literal(crate::ast::Literal::Number(n)) if !n.contains('.') && !n.starts_with('-'));
                let external = matches!(&**e, Expression::Identifier(id) if self.external_values.iter().any(|v| v == &id.text || v == &id.pratipadika));
                if !whole && !external {
                    self.warnings.push(format!("Grammar error: `{}` takes a whole number of rows, or an external value (`बाह्या सञ्ज्ञा`)", what));
                }
            }
        }
        // A subquery used as one value has one column.
        for col in &dql.select.columns {
            self.check_one_column(&col.expr);
        }
    }

    fn check_one_column(&mut self, expr: &Expression) {
        if let Expression::Subquery(sub) = expr {
            let wildcard = sub.select.columns.iter().any(|c| matches!(c.expr, Expression::Wildcard));
            if sub.select.columns.len() != 1 || wildcard {
                self.warnings.push(format!(
                    "Grammar error: a subquery used as a value, or as the list of `… इत्येषु अस्ति`, gives one column; this one gives {}",
                    if wildcard { "every column".to_string() } else { sub.select.columns.len().to_string() }
                ));
            }
        }
    }

    fn has_window(expr: &Expression) -> bool {
        match expr {
            Expression::FunctionCall { window: Some(_), .. } => true,
            Expression::FunctionCall { args, .. } => args.iter().any(Self::has_window),
            Expression::BinaryOp { left, right, .. } | Expression::LogicalOp { left, right, .. }
            | Expression::SanskritComparison { left, right, .. } => Self::has_window(left) || Self::has_window(right),
            Expression::Between { expr, low, high, .. } => Self::has_window(expr) || Self::has_window(low) || Self::has_window(high),
            Expression::Aggregate { expr, .. } | Expression::Cast { expr, .. } => Self::has_window(expr),
            _ => false,
        }
    }

    /// The `<column> <value>` pairs of an INSERT or UPDATE list.
    fn assigned_columns(expr: &Expression) -> Vec<String> {
        match expr {
            Expression::LogicalOp { left, op: crate::ast::LogicalOperator::And, right } => {
                let mut v = Self::assigned_columns(left);
                v.extend(Self::assigned_columns(right));
                v
            }
            Expression::BinaryOp { left, .. } | Expression::SanskritComparison { left, .. } => match &**left {
                Expression::Identifier(id) => vec![id.text.clone()],
                Expression::FieldAccess { field, .. } => vec![field.text.clone()],
                _ => vec![],
            },
            _ => vec![],
        }
    }

    fn check_dml_shape(&mut self, dml: &crate::ast::DmlStatement) {
        use crate::ast::DmlStatement::*;
        let (columns, what) = match dml {
            Insert { values, .. } => (Self::assigned_columns(values), "inserted"),
            Update { set_clause, .. } => (Self::assigned_columns(&set_clause.assignments), "changed"),
            InsertSelect { columns: Some(cols), query, .. } => {
                let wildcard = query.select.columns.iter().any(|c| matches!(c.expr, Expression::Wildcard));
                if !wildcard && cols.len() != query.select.columns.len() {
                    let n = |k: usize| if k == 1 { "1 column".to_string() } else { format!("{} columns", k) };
                    self.warnings.push(format!(
                        "Grammar error: {} named but the query selects {}",
                        if cols.len() == 1 { "1 column is".to_string() } else { format!("{} columns are", cols.len()) },
                        n(query.select.columns.len())
                    ));
                }
                (cols.iter().map(|c| c.text.clone()).collect(), "inserted")
            }
            _ => return,
        };
        let mut seen = std::collections::HashSet::new();
        if let Some(dup) = columns.iter().find(|c| !seen.insert(c.as_str())) {
            self.warnings.push(format!("Grammar error: `{}` is {} twice in one statement", dup, what));
        }
    }

    /// The genitive pronoun of a column's gender and number (`इत्यस्य`,
    /// `इत्यस्याः` …).
    fn genitive_pronoun(gender: Linga, vachana: Vachana) -> &'static str {
        match (gender, vachana) {
            (_, Vachana::Dvi) => "इत्यनयोः",
            (Linga::Feminine, Vachana::Eka) => "इत्यस्याः",
            (Linga::Feminine, Vachana::Bahu) => "इत्यासाम्",
            (_, Vachana::Eka) => "इत्यस्य",
            (_, Vachana::Bahu) => "इत्येषाम्",
        }
    }

    fn check_table_shape(&mut self, columns: &[crate::ast::ColumnDef]) {
        use crate::ast::Constraint;
        // Placed at the second key.
        if let Some(second) = columns.iter().filter(|c| c.constraints.contains(&Constraint::PrimaryKey)).nth(1) {
            self.warnings.push(Diagnostic::SeveralPrimaryKeys { word: second.name.text.clone(), location: Location::tokens(second.name.span) }.labelled());
        }
        let mut physical = std::collections::HashSet::new();
        for col in columns {
            let name = col.sql_name.clone().unwrap_or_else(|| col.name.text.clone());
            if !physical.insert(name.clone()) {
                self.warnings.push(Diagnostic::DuplicateColumnName { name, location: Location::tokens(col.name.span) }.labelled());
            }
            let c = &col.constraints;
            if c.contains(&Constraint::AutoIncrement)
                && (!c.contains(&Constraint::PrimaryKey) || col.data_type != crate::ast::DataType::Integer)
            {
                self.warnings.push(Diagnostic::CounterNotIntegerKey { word: col.name.text.clone(), location: Location::tokens(col.name.span) }.labelled());
            }
            if c.contains(&Constraint::NotNull) && c.contains(&Constraint::Null) {
                self.warnings.push(Diagnostic::RequiredAndOptional { word: col.name.text.clone(), location: Location::tokens(col.name.span) }.labelled());
            }
        }
    }

    /// A name reaches SQL as written. PostgreSQL keeps 63 bytes of a name,
    /// about 21 Devanagari letters, cutting mid-akshara, and two long names
    /// can then collide; so a longer one is an error on both dialects, and
    /// one source compiles on both.
    fn check_name_length(&mut self, name: &str) {
        if name.len() > 63 {
            self.warnings.push(Diagnostic::NameTooLong { name: name.to_string(), bytes: name.len(), location: None }.labelled());
        }
    }

    fn is_genitive_plural(expr: &Expression) -> bool {
        let id = match expr {
            Expression::Identifier(id) => id,
            Expression::FieldAccess { field, .. } => field,
            _ => return false,
        };
        id.vibhakti_form.vibhakti == crate::types::Vibhakti::Shashthi && id.vibhakti_form.vachana == Vachana::Bahu
    }

    /// A column is read in the singular; its genitive plural is only an
    /// aggregate's argument (`मूल्यानाम् योगः`, "the sum of the prices").
    fn check_not_genitive_plural(&mut self, expr: &Expression) {
        if Self::is_genitive_plural(expr) {
            let word = match expr {
                Expression::Identifier(id) => &id.text,
                Expression::FieldAccess { field, .. } => &field.text,
                _ => return,
            };
            self.warnings.push(format!(
                "Grammar error: `{}` is a genitive plural, which is only an aggregate's argument (`… योगः`); here the column is in the singular",
                word
            ));
        }
    }

    fn check_gerund_object(&mut self, operand: &Expression, gerund: &str) {
        let (word, context) = match operand {
            Expression::Identifier(id) => (
                &id.text,
                self.current_scope.clone().or_else(|| self.current_table_context.clone()),
            ),
            Expression::FieldAccess { object, field } => match &**object {
                Expression::Identifier(obj) => (&field.text, Some(if obj.pratipadika.is_empty() { obj.text.clone() } else { obj.pratipadika.clone() })),
                _ => return,
            },
            _ => return,
        };
        if let Some(accusative) = self.schema.column_case_form(word, context.as_deref(), crate::types::Vibhakti::Dvitiya) {
            if &accusative != word {
                self.warnings.push(format!(
                    "Grammar error: the object of `{}` is in the accusative: write `{}`, not `{}`",
                    gerund, accusative, word
                ));
            }
        }
    }

    fn visit_expression(&mut self, expr: &Expression) {
        match expr {
            Expression::Subquery(dql) => self.visit_dql(dql),
            Expression::FunctionCall { name, args, window, pronoun_token } => {
                for arg in args { self.visit_expression(arg); }
                if name == "ऋणात्मक" {
                    let numeric = args.first().and_then(|a| self.get_expr_sql_type(a)).map_or(true, |t| {
                        let t = t.to_ascii_lowercase();
                        !(t.contains("text") || t.contains("char") || t.contains("date") || t.contains("time"))
                    });
                    if !numeric {
                        self.warnings.push("Grammar error: `ऋणात्मक` makes a number negative; this column does not hold numbers".to_string());
                    }
                    if let (Some(word), Some(value)) = (pronoun_token, args.first()) {
                        self.check_negative_agreement(word, value);
                    }
                    return;
                }
                if !matches!(name.as_str(), "SUM" | "COUNT" | "AVG" | "MAX" | "MIN") {
                    args.iter().for_each(|arg| self.check_not_genitive_plural(arg));
                }
                if let Some(w) = window {
                    w.partition_by.iter().for_each(|p| self.check_not_genitive_plural(p));
                    w.order_by.iter().for_each(|o| self.check_not_genitive_plural(&o.expr));
                    for p in &w.partition_by { self.visit_expression(p); }
                    for o in &w.order_by { self.visit_expression(&o.expr); }
                    if let Some(ref f) = w.frame {
                        self.check_frame(f);
                        match &f.start {
                            crate::ast::FrameBound::Preceding(e) | crate::ast::FrameBound::Following(e) => {
                                self.visit_expression(e);
                            }
                            _ => {}
                        }
                        if let Some(ref end) = f.end {
                            match end {
                                crate::ast::FrameBound::Preceding(e) | crate::ast::FrameBound::Following(e) => {
                                    self.visit_expression(e);
                                }
                                _ => {}
                            }
                        }
                    }
                }
                // The pronoun of a further operand agrees with the first:
                // `मूल्यस्य २ इत्यनेन शेषः`, `सङ्ख्यायाः २ इत्यनया शेषः`.
                if let (true, Some(p_id)) = (args.len() > 1, pronoun_token) {
                    if let (Some(gender), _) = self.get_expr_gender_and_vachana(&args[0]) {
                        let expected = if gender == Linga::Feminine { "इत्यनया" } else { "इत्यनेन" };
                        if p_id.text != expected {
                            self.warnings.push(Diagnostic::PronounAgreement {
                                pronoun: p_id.text.clone(),
                                gender,
                                vachana: Vachana::Eka,
                                expected: Some(expected.to_string()),
                                location: Location::tokens(p_id.span),
                            }.labelled());
                        }
                    }
                }
                if args.len() == 1 {
                    let (arg_gender, arg_vachana) = self.get_expr_gender_and_vachana(&args[0]);
                    if let Some(gender) = arg_gender {
                        let vachana = arg_vachana.unwrap_or(Vachana::Eka);
                        if let Some(p_id) = pronoun_token {
                            let p_text = &p_id.text;
                            let expected = Self::genitive_pronoun(gender, vachana);
                            if p_text != expected {
                                self.warnings.push(Diagnostic::PronounAgreement {
                                    pronoun: p_text.clone(),
                                    gender,
                                    vachana,
                                    expected: Some(expected.to_string()),
                                    location: Location::tokens(p_id.span),
                                }.labelled());
                            }
                        }
                    }
                }
            },
            // `१.२.३` is not a number.
            Expression::Literal(crate::ast::Literal::Number(n)) if n.matches('.').count() > 1 => {
                self.warnings.push(format!("Grammar error: `{}` is not a number: it has more than one decimal point", n));
            }
            Expression::SanskritComparison { left, op, right, pronoun, adjective } => {
                self.visit_expression(left);
                self.visit_expression(right);
                self.check_one_column(right);
                self.check_comparison_kinds(left, op, right);

                let (col_gender, col_vachana) = self.get_expr_gender_and_vachana(left);

                if let Some(gender) = col_gender {
                    let vachana = col_vachana.unwrap_or(Vachana::Eka);
                    // Pronoun check (Tritiya / Panchami / Saptami for IN)
                    if let Some(p_id) = pronoun {
                        let p = &p_id.text;
                        let is_in = matches!(op, crate::ast::BinaryOperator::In | crate::ast::BinaryOperator::NotIn);
                        // The list's pronoun is a locative of इदम् for the
                        // number of values: dual इत्यनयोः, plural इत्येषु,
                        // feminine इत्यासु.
                        let item_count = Self::count_in_list_items(right);
                        let in_pronoun = match item_count {
                            2 => "इत्यनयोः",
                            _ if gender == Linga::Feminine => "इत्यासु",
                            _ => "इत्येषु",
                        };
                        let ok = if is_in {
                            p == in_pronoun
                        } else {
                            let mut matches = Self::pronoun_matches(p, gender, vachana);
                            if !matches && !matches!(**right, Expression::Literal(_)) {
                                let (mut r_gender, mut r_vachana) = self.get_expr_gender_and_vachana(right);
                                if r_gender.is_none() {
                                    // A named query that holds one value has
                                    // the gender it was declared with.
                                    if let Expression::Identifier(r_id) = &**right {
                                        r_gender = self.schema.named_value_gender(&r_id.text);
                                        r_vachana = r_gender.map(|_| Vachana::Eka);
                                    }
                                }
                                if let Some(rg) = r_gender {
                                    let rv = r_vachana.unwrap_or(Vachana::Eka);
                                    matches = Self::pronoun_matches(p, rg, rv);
                                }
                            }
                            matches
                        };
                        if !ok && is_in && item_count > 2 && matches!(p.as_str(), "इत्येषु" | "इत्यासु") {
                            // Right number, wrong gender.
                            self.warnings.push(Diagnostic::ListPronounGender {
                                pronoun: p.clone(),
                                feminine: gender == Linga::Feminine,
                                expected: in_pronoun.to_string(),
                                location: Location::tokens(p_id.span),
                            }.labelled());
                        } else if !ok && is_in {
                            self.warnings.push(format!(
                                "Grammar error: the list has {} values, so its pronoun is the locative `{}`, not `{}`",
                                item_count, in_pronoun, p
                            ));
                        } else if !ok && !p.starts_with("इत्य") {
                            // A column in the instrumental, not the pronoun.
                            self.warnings.push(format!(
                                "Grammar error: `{}` is a column in the instrumental; a compared column is named with the pronoun: `पुस्तकस्य प्रकाशनवर्षम् इत्यनेन समम्`",
                                p
                            ));
                        } else if !ok {
                            self.warnings.push(Diagnostic::PronounAgreement {
                                pronoun: p.clone(),
                                gender,
                                vachana,
                                expected: expected_pronoun(p, gender, vachana).map(str::to_string),
                                location: Location::tokens(p_id.span),
                            }.labelled());
                        }
                    }

                    // Adjective check
                    if let Some(adj_id) = adjective {
                        let adj = &adj_id.text;
                        // सदृश takes ङीप् in the feminine (सदृशी, 4.1.15),
                        // the others टाप् (समा, अधिका, न्यूना, रिक्ता).
                        let ok = match adj.as_str() {
                            "अनुरूपेण" => true,
                            _ => match gender {
                                Linga::Masculine => match vachana {
                                    Vachana::Eka => matches!(adj.as_str(), "समः" | "अधिकः" | "न्यूनः" | "रिक्तः" | "सदृशः"),
                                    Vachana::Dvi => matches!(adj.as_str(), "समौ" | "अधिकौ" | "न्यूनौ" | "रिक्तौ"),
                                    Vachana::Bahu => matches!(adj.as_str(), "समाः" | "अधिकाः" | "न्यूनाः" | "रिक्ताः"),
                                },
                                Linga::Feminine => match vachana {
                                    Vachana::Eka => matches!(adj.as_str(), "समा" | "अधिका" | "न्यूना" | "रिक्ता" | "सदृशी"),
                                    Vachana::Dvi => matches!(adj.as_str(), "समे" | "अधिके" | "न्यूने" | "रिक्ते"),
                                    Vachana::Bahu => matches!(adj.as_str(), "समाः" | "अधिकाः" | "न्यूनाः" | "रिक्ताः"),
                                },
                                Linga::Neuter => match vachana {
                                    Vachana::Eka => matches!(adj.as_str(), "समम्" | "अधिकम्" | "न्यूनम्" | "रिक्तम्" | "सदृशम्"),
                                    Vachana::Dvi => matches!(adj.as_str(), "समे" | "अधिके" | "न्यूने" | "रिक्ते"),
                                    Vachana::Bahu => matches!(adj.as_str(), "समानि" | "अधिकानि" | "न्यूनानि" | "रिक्तानि"),
                                },
                            }
                        };
                        if !ok {
                            self.warnings.push(Diagnostic::AdjectiveAgreement {
                                adjective: adj.clone(),
                                gender,
                                vachana,
                                expected: expected_adjective(adj, gender, vachana),
                                agreeing: self.columns_agreeing_with(adj),
                                location: Location::tokens(adj_id.span),
                            }.labelled());
                        }
                    }
                }
            },
            Expression::BinaryOp { left, right, op } => {
                self.visit_expression(left);
                self.visit_expression(right);
                // A date is no number: `sale_date + 7` was 2030 on SQLite, which
                // read the text as its year, and a week later on PostgreSQL.
                for operand in [&**left, &**right] {
                    let is_date = self.get_expr_sql_type(operand).is_some_and(|t| {
                        let t = t.to_ascii_lowercase();
                        t.contains("date") || t.contains("time")
                    });
                    if is_date {
                        self.warnings.push("Grammar error: arithmetic on a date is not available, since SQLite and PostgreSQL read it differently; `अन्तरम्` gives the days from a date to today, and `वर्षम्`, `मासः` and `दिनम्` its parts".to_string());
                    }
                }
                if matches!(op, crate::ast::BinaryOperator::Add | crate::ast::BinaryOperator::Subtract | crate::ast::BinaryOperator::Multiply | crate::ast::BinaryOperator::Divide) {
                    for operand in [&**left, &**right] {
                        if let Some(kind @ (ValueKind::Text | ValueKind::Boolean)) = self.value_kind(operand) {
                            self.warnings.push(Diagnostic::ValueKinds {
                                first: Self::shown(operand),
                                first_kind: kind,
                                second: String::new(),
                                second_kind: ValueKind::Number,
                                meeting: KindMeeting::Arithmetic,
                                location: Self::expr_location(operand),
                            }.labelled());
                        }
                    }
                }
                // The object of a gerund is in the accusative: what is taken
                // away (`… अपकर्षम् विशोध्य`) and what is divided (`भण्डारम्
                // २ विभज्य`). A neuter's accusative is its nominative, so the
                // word is compared with the column's own accusative.
                match op {
                    crate::ast::BinaryOperator::Subtract => self.check_gerund_object(right, "विशोध्य"),
                    crate::ast::BinaryOperator::Divide => self.check_gerund_object(left, "विभज्य"),
                    _ => {}
                }
            },
            Expression::LogicalOp { left, right, .. } => {
                self.visit_expression(left);
                self.visit_expression(right);
            },
            Expression::Case { cases } => {
                 for case in cases {
                     if let Some(c) = &case.condition { self.visit_expression(c); }
                     self.visit_expression(&case.result);
                 }
            },
            Expression::Aggregate { expr, func, distinct_token, pronoun_token, .. } => {
                // `सर्वम् इत्यस्य गणना` reads as counting the word "everything";
                // COUNT(*) counts rows (expert review F5).
                if matches!(**expr, Expression::Wildcard) && pronoun_token.is_some() {
                    self.warnings.push("Grammar error: what is counted is rows: write `पङ्क्तीनाम् गणना`, not `सर्वम् इत्यस्य गणना`".to_string());
                }
                // A sum or an average is of numbers: SUM over text was 0 on
                // SQLite and an error on PostgreSQL.
                if matches!(func, crate::ast::AggFunc::Sum | crate::ast::AggFunc::Avg) {
                    let kind = match self.get_expr_sql_type(expr).as_deref() {
                        Some("text") => Some("text"),
                        Some("date") => Some("a date"),
                        Some("boolean") => Some("true or false"),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        let word = if matches!(func, crate::ast::AggFunc::Sum) { "योगः" } else { "माध्यम्" };
                        self.warnings.push(format!("Grammar error: `{}` is of numbers, and this column holds {}; SQLite would read it as 0 and PostgreSQL refuses it", word, kind));
                    }
                }
                self.visit_expression(expr);
                let (op_gender, op_vachana) = self.get_expr_gender_and_vachana(expr);
                if let Some(gender) = op_gender {
                    let vachana = op_vachana.unwrap_or(Vachana::Eka);
                    // विशिष्ट- agrees with the word it qualifies, which may be
                    // the genitive plural: `विशिष्टानाम् भाषाणाम् गणना`.
                    let word_vachana = if Self::is_genitive_plural(expr) { Vachana::Bahu } else { vachana };
                    if let Some(d_id) = distinct_token {
                        let d_text = &d_id.text;
                        let expected = match (gender, word_vachana) {
                            (_, Vachana::Dvi) => "विशिष्टयोः",
                            (_, Vachana::Bahu) => "विशिष्टानाम्",
                            (Linga::Feminine, Vachana::Eka) => "विशिष्टायाः",
                            (_, Vachana::Eka) => "विशिष्टस्य",
                        };
                        if d_text != expected {
                            self.warnings.push(Diagnostic::AdjectiveAgreement {
                                adjective: d_text.clone(),
                                gender,
                                vachana: word_vachana,
                                expected: Some(expected.to_string()),
                                agreeing: Vec::new(),
                                location: Location::tokens(d_id.span),
                            }.labelled());
                        }
                    }
                    if let Some(p_id) = pronoun_token {
                        let p_text = &p_id.text;
                        let expected = Self::genitive_pronoun(gender, vachana);
                        if p_text != expected {
                            self.warnings.push(Diagnostic::PronounAgreement {
                                pronoun: p_text.clone(),
                                gender,
                                vachana,
                                expected: Some(expected.to_string()),
                                location: Location::tokens(p_id.span),
                            }.labelled());
                        }
                    }
                }
            },
            Expression::Cast { expr, .. } => self.visit_expression(expr),
            Expression::Between { expr, low, high, .. } => {
                self.visit_expression(expr);
                self.visit_expression(low);
                self.visit_expression(high);
                self.check_range_bounds(expr, low, high);
                if let Some(kind) = self.value_kind(expr) {
                    for bound in [&**low, &**high] {
                        let bound_kind = self.value_kind(bound);
                        self.check_kinds_meet(expr, kind, bound, bound_kind, KindMeeting::Compare);
                    }
                }
            }
            Expression::Exists { subquery, .. } => {
                self.visit_dql(subquery);
            }
            Expression::FieldAccess { object, field: _ } => {
                self.visit_expression(object);
                if let Expression::Identifier(obj_id) = &**object {
                    let table_name = &obj_id.text;
                    let table_pratipadika = if obj_id.pratipadika.is_empty() {
                        table_name
                    } else {
                        &obj_id.pratipadika
                    };
                    
                    if let Some(table_info) = self.schema.tables.get(table_pratipadika) {
                        let actual_gender = table_info.gender;
                        let vachana = obj_id.vibhakti_form.vachana;
                        // The table's own genitive, from its declared stem;
                        // a stem the morphology cannot decline is not judged.
                        let genitive = crate::morphology::MorphologyEngine::new()
                            .and_then(|mut m| m.decline_with_gender(&table_info.pratipadika, actual_gender, vachana))
                            .ok()
                            .and_then(|t| t.forms.get(&Vibhakti::Shashthi).cloned());
                        if let Some(expected) = genitive.filter(|g| g != table_name) {
                            self.warnings.push(Diagnostic::QualifierNotGenitive {
                                word: table_name.clone(),
                                stem: table_info.pratipadika.clone(),
                                expected,
                                location: Location::tokens(obj_id.span),
                            }.labelled());
                        }
                    }
                }
            }
            Expression::SetOp(set_op) => {
                self.visit_set_op(set_op);
            }
            Expression::NamedArg { value, .. } => {
                self.visit_expression(value);
            }
            _ => {}
        }
    }

}

/// The form of a comparison adjective's family (सम, अधिक, न्यून, रिक्त,
/// सदृश) that agrees with `gender` and `vachana`.
pub(crate) fn expected_adjective(adj: &str, gender: Linga, vachana: Vachana) -> Option<String> {
    let family = ["सदृश", "अधिक", "न्यून", "रिक्त", "सम"].into_iter().find(|s| adj.starts_with(s))?;
    let ending = match (gender, vachana) {
        (Linga::Masculine, Vachana::Eka) => "ः",
        (Linga::Masculine, Vachana::Dvi) => "ौ",
        (Linga::Masculine, Vachana::Bahu) => "ाः",
        (Linga::Feminine, Vachana::Eka) => if family == "सदृश" { "ी" } else { "ा" },
        (Linga::Feminine, Vachana::Dvi) => "े",
        (Linga::Feminine, Vachana::Bahu) => "ाः",
        (Linga::Neuter, Vachana::Eka) => "म्",
        (Linga::Neuter, Vachana::Dvi) => "े",
        (Linga::Neuter, Vachana::Bahu) => "ानि",
    };
    Some(format!("{}{}", family, ending))
}

/// The genders and numbers a comparison adjective's form agrees with
/// (`न्यूनः`: masculine singular; `समे`: feminine or neuter dual).
fn adjective_agreements(adj: &str) -> Vec<(Linga, Vachana)> {
    let Some(family) = ["सदृश", "अधिक", "न्यून", "रिक्त", "सम"].into_iter().find(|s| adj.starts_with(s)) else { return Vec::new() };
    let all = [Linga::Masculine, Linga::Feminine, Linga::Neuter]
        .into_iter()
        .flat_map(|g| [Vachana::Eka, Vachana::Dvi, Vachana::Bahu].into_iter().map(move |v| (g, v)));
    all.filter(|(g, v)| expected_adjective(family, *g, *v).as_deref() == Some(adj)).collect()
}

/// The pronoun of the same case as `p` (instrumental `इत्यनेन`… or ablative
/// `इत्यस्मात्`…) that agrees with `gender` and `vachana`.
fn expected_pronoun(p: &str, gender: Linga, vachana: Vachana) -> Option<&'static str> {
    let instrumental = matches!(p, "इत्यनेन" | "इत्यनया" | "इत्येभिः" | "इत्याभिः" | "इत्याभ्याम्");
    // इत्येषाम् / इत्यासाम् / इत्यनयोः are genitives, written here in place
    // of an ablative; the ablative plural is इत्येभ्यः / इत्याभ्यः.
    let ablative = matches!(p, "इत्यस्मात्" | "इत्यस्याः" | "इत्येभ्यः" | "इत्याभ्यः" | "इत्येषाम्" | "इत्यासाम्" | "इत्यनयोः");
    let feminine = gender == Linga::Feminine;
    match (instrumental, ablative, vachana) {
        (true, _, Vachana::Eka) => Some(if feminine { "इत्यनया" } else { "इत्यनेन" }),
        (true, _, Vachana::Dvi) => Some("इत्याभ्याम्"),
        (true, _, Vachana::Bahu) => Some(if feminine { "इत्याभिः" } else { "इत्येभिः" }),
        (_, true, Vachana::Eka) => Some(if feminine { "इत्यस्याः" } else { "इत्यस्मात्" }),
        (_, true, Vachana::Dvi) => Some("इत्याभ्याम्"),
        (_, true, Vachana::Bahu) => Some(if feminine { "इत्याभ्यः" } else { "इत्येभ्यः" }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Vachana, Linga, VibhaktiForm, Vibhakti, SymbolType};
    use crate::ast::{Expression, Identifier, AstNode, DqlStatement, SourceClause, SelectClause, SelectItem, BinaryOperator};
    use crate::schema::{Schema, TableInfo, ColumnInfo};
    use std::collections::HashMap;

    fn make_test_schema() -> Schema {
        let mut tables = HashMap::new();
        
        // Table name is "विभागाः" (Masculine Plural)
        let mut fields = HashMap::new();
        fields.insert("क्रमाङ्क".to_string(), ColumnInfo {
            sql_name: "id".to_string(),
            sql_type: "integer".to_string(),
            gender: Linga::Masculine,
            pratipadika: "क्रमाङ्क".to_string(),
            vachana: Some(Vachana::Eka),
        });
        fields.insert("नाम".to_string(), ColumnInfo {
            sql_name: "name".to_string(),
            sql_type: "text".to_string(),
            gender: Linga::Neuter,
            pratipadika: "नाम".to_string(),
            vachana: Some(Vachana::Eka),
        });
        
        let mut form_map = HashMap::new();
        form_map.insert("विभागाः".to_string(), "विभाग".to_string());
        
        let mut column_form_map = HashMap::new();
        column_form_map.insert("क्रमाङ्कः".to_string(), "क्रमाङ्क".to_string());
        column_form_map.insert("नाम".to_string(), "नाम".to_string());

        tables.insert("विभाग".to_string(), TableInfo {
            sql_name: "sections".to_string(),
            gender: Linga::Masculine,
            pratipadika: "विभाग".to_string(),
            fields,
            form_map,
            column_form_map,
            primary_key_sql_name: None,
        });

        Schema {
            dialect: "sqlite".to_string(),
            tables,
            ..Default::default()
        }
    }

    #[test]
    fn test_gender_concordance() {
        let schema = make_test_schema();
        
        // 1. Valid Masculine check: (क्रमाङ्कः ५ इत्यनेन समः अस्ति)
        let left = Expression::Identifier(Identifier {
            text: "क्रमाङ्कः".to_string(),
            vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
            pratipadika: "क्रमाङ्क".to_string(),
            symbol_type: SymbolType::Column,
            span: None,
        });
        let right = Expression::Literal(crate::ast::Literal::Number("5".to_string()));
        
        let pronoun = Some(Identifier {
            text: "इत्यनेन".to_string(),
            vibhakti_form: VibhaktiForm::new(Vibhakti::Tritiya, Vachana::Eka),
            pratipadika: "इति".to_string(),
            symbol_type: SymbolType::Variable,
            span: None,
        });
        
        let adjective = Some(Identifier {
            text: "समः".to_string(),
            vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
            pratipadika: "सम".to_string(),
            symbol_type: SymbolType::Variable,
            span: None,
        });
        
        let valid_masc = Expression::SanskritComparison {
            left: Box::new(left.clone()),
            op: BinaryOperator::Equal,
            right: Box::new(right.clone()),
            pronoun: pronoun.clone(),
            adjective: adjective.clone(),
        };

        let mut validator = Validator::new(&schema);
        validator.current_table_context = Some("विभाग".to_string());
        
        let ast = AstNode::Statement(crate::ast::Statement::Dql(DqlStatement {
            select: SelectClause { columns: vec![SelectItem { expr: left.clone(), alias: None, alias_decl: None }], distinct: false },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: Some(crate::ast::WhereClause { condition: Box::new(valid_masc) }),
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));
        
        let diags = validator.validate(&ast).unwrap();
        assert!(diags.is_empty(), "Expected no diagnostics, but got: {:?}", diags);

        // 2. Invalid Pronoun check: (क्रमाङ्कः ५ इत्यनया समः अस्ति) - mismatch pronoun
        let invalid_pronoun = Some(Identifier {
            text: "इत्यनया".to_string(),
            vibhakti_form: VibhaktiForm::new(Vibhakti::Tritiya, Vachana::Eka),
            pratipadika: "इति".to_string(),
            symbol_type: SymbolType::Variable,
            span: None,
        });
        
        let invalid_p_expr = Expression::SanskritComparison {
            left: Box::new(left.clone()),
            op: BinaryOperator::Equal,
            right: Box::new(right.clone()),
            pronoun: invalid_pronoun,
            adjective: adjective.clone(),
        };
        
        let ast_invalid_p = AstNode::Statement(crate::ast::Statement::Dql(DqlStatement {
            select: SelectClause { columns: vec![SelectItem { expr: left.clone(), alias: None, alias_decl: None }], distinct: false },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: Some(crate::ast::WhereClause { condition: Box::new(invalid_p_expr) }),
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));
        
        let diags = validator.validate(&ast_invalid_p).unwrap();
        assert!(diags.is_empty(), "Expected no diagnostics, but got: {:?}", diags);
        assert_eq!(validator.warnings.len(), 1, "{:?}", validator.warnings);
        assert!(validator.warnings[0].contains("must agree with the column"), "{:?}", validator.warnings);

        // 3. Invalid Adjective check: (क्रमाङ्कः ५ इत्यनेन समा अस्ति) - mismatch adjective
        let invalid_adj = Some(Identifier {
            text: "समा".to_string(),
            vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
            pratipadika: "सम".to_string(),
            symbol_type: SymbolType::Variable,
            span: None,
        });
        
        let invalid_adj_expr = Expression::SanskritComparison {
            left: Box::new(left.clone()),
            op: BinaryOperator::Equal,
            right: Box::new(right.clone()),
            pronoun: pronoun.clone(),
            adjective: invalid_adj,
        };
        
        let ast_invalid_adj = AstNode::Statement(crate::ast::Statement::Dql(DqlStatement {
            select: SelectClause { columns: vec![SelectItem { expr: left.clone(), alias: None, alias_decl: None }], distinct: false },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: Some(crate::ast::WhereClause { condition: Box::new(invalid_adj_expr) }),
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));
        
        let diags = validator.validate(&ast_invalid_adj).unwrap();
        assert!(diags.is_empty(), "Expected no diagnostics, but got: {:?}", diags);
        assert_eq!(validator.warnings.len(), 1, "{:?}", validator.warnings);
        assert!(validator.warnings[0].contains("must agree with the column"), "{:?}", validator.warnings);
    }

    #[test]
    fn test_grammar_and_agreement_validation() {
        let schema = make_test_schema();

        // 1. Test Source Table Ablative Plural check
        let mut validator = Validator::new(&schema);
        let invalid_source_ast = AstNode::Statement(crate::ast::Statement::Dql(DqlStatement {
            select: SelectClause { columns: vec![], distinct: false },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: None,
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));
        // A table read in the singular is refused, with its plural (internal
        // issue 0011).
        let error = validator.validate(&invalid_source_ast).unwrap_err().to_string();
        assert!(error.contains("`विभागः` is the singular nominative [एकवचनम्, प्रथमा विभक्तिः] of `विभाग`"), "{}", error);
        assert!(error.contains("write `विभागेभ्यः`"), "{}", error);
        // A plural in the wrong case is still told the ablative plural.
        let mut validator = Validator::new(&schema);
        let mut nominative_plural = invalid_source_ast.clone();
        if let AstNode::Statement(crate::ast::Statement::Dql(dql)) = &mut nominative_plural {
            dql.source.table.text = "विभागाः".to_string();
            dql.source.table.vibhakti_form = VibhaktiForm::new(Vibhakti::Prathama, Vachana::Bahu);
        }
        validator.validate(&nominative_plural).unwrap();
        assert!(validator.warnings.iter().any(|w| w.contains("is the table read from, so it is the plural ablative [बहुवचनम्, पञ्चमी विभक्तिः]")));

        // 2. Test Subject-Verb Agreement check
        let mut validator = Validator::new(&schema);
        let invalid_verb_ast = AstNode::Statement(crate::ast::Statement::Dql(DqlStatement {
            select: SelectClause {
                columns: vec![
                    crate::ast::SelectItem {
                        expr: Expression::Identifier(Identifier {
                            text: "नाम".to_string(),
                            vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                            pratipadika: "नाम".to_string(),
                            symbol_type: SymbolType::Column,
                            span: None,
                        }),
                        alias: None, alias_decl: None,
                    }
                ],
                distinct: false,
            },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: None,
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियेताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));
        validator.validate(&invalid_verb_ast).unwrap();
        assert!(validator.warnings.iter().any(|w| w.contains("selected: the verb is the")), "{:?}", validator.warnings);

        // 3. Test Qualified Field Access Table Gender Mismatch
        let mut validator = Validator::new(&schema);
        let field_access_expr = Expression::FieldAccess {
            object: Box::new(Expression::Identifier(Identifier {
                text: "विभागायाः".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Shashthi, Vachana::Eka),
                pratipadika: "विभाग".to_string(),
                symbol_type: SymbolType::Table,
                span: None,
            })),
            field: Identifier {
                text: "नाम".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "नाम".to_string(),
                symbol_type: SymbolType::Column,
                span: None,
            },
        };
        let field_access_ast = AstNode::Statement(crate::ast::Statement::Dql(DqlStatement {
            select: SelectClause {
                columns: vec![crate::ast::SelectItem { expr: field_access_expr, alias: None, alias_decl: None }],
                distinct: false,
            },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: None,
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));
        validator.validate(&field_access_ast).unwrap();
        assert!(validator.warnings.iter().any(|w| w.contains("names whose column follows, so it is the genitive of")));
    }

    #[test]
    fn test_set_operations_validation() {
        let schema = make_test_schema();

        // Subquery 1: (विभागक्रमाङ्कः) select item: id (Masculine)
        let q1 = Expression::Subquery(Box::new(DqlStatement {
            select: SelectClause {
                columns: vec![crate::ast::SelectItem {
                    expr: Expression::Identifier(Identifier {
                        text: "क्रमाङ्कः".to_string(),
                        vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                        pratipadika: "क्रमाङ्क".to_string(),
                        symbol_type: SymbolType::Column,
                        span: None,
                    }),
                    alias: None, alias_decl: None,
                }],
                distinct: false,
            },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: None,
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));

        // Subquery 2: select item: name (Neuter) -> triggers gender mismatch
        let q2 = Expression::Subquery(Box::new(DqlStatement {
            select: SelectClause {
                columns: vec![crate::ast::SelectItem {
                    expr: Expression::Identifier(Identifier {
                        text: "नाम".to_string(),
                        vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                        pratipadika: "नाम".to_string(),
                        symbol_type: SymbolType::Column,
                        span: None,
                    }),
                    alias: None, alias_decl: None,
                }],
                distinct: false,
            },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: None,
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));

        // Subquery 3: select items: id, name -> triggers arity mismatch
        let q3 = Expression::Subquery(Box::new(DqlStatement {
            select: SelectClause {
                columns: vec![
                    crate::ast::SelectItem {
                        expr: Expression::Identifier(Identifier {
                            text: "क्रमाङ्कः".to_string(),
                            vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                            pratipadika: "क्रमाङ्क".to_string(),
                            symbol_type: SymbolType::Column,
                            span: None,
                        }),
                        alias: None, alias_decl: None,
                    },
                    crate::ast::SelectItem {
                        expr: Expression::Identifier(Identifier {
                            text: "नाम".to_string(),
                            vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                            pratipadika: "नाम".to_string(),
                            symbol_type: SymbolType::Column,
                            span: None,
                        }),
                        alias: None, alias_decl: None,
                    }
                ],
                distinct: false,
            },
            source: SourceClause {
                derived: None,
                table: Identifier {
                    text: "विभागेभ्यः".to_string(),
                    vibhakti_form: VibhaktiForm::new(Vibhakti::Panchami, Vachana::Bahu),
                    pratipadika: "विभाग".to_string(),
                    symbol_type: SymbolType::Table,
                    span: None,
                },
            },
            joins: vec![],
            where_clause: None,
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            verb_token: Some(Identifier {
                text: "आह्रियताम्".to_string(),
                vibhakti_form: VibhaktiForm::new(Vibhakti::Prathama, Vachana::Eka),
                pratipadika: "आह्रियताम्".to_string(),
                symbol_type: SymbolType::Variable,
                span: None,
            }),
        }));

        let set_op_ast = AstNode::Statement(crate::ast::Statement::SetOp(SetOpStatement {
            queries: vec![q1, q2, q3],
            op: crate::ast::SetOperation::Union,
            use_all: true,
        }));

        let mut validator = Validator::new(&schema);
        validator.validate(&set_op_ast).unwrap();

        println!("SetOp Warnings: {:#?}", validator.warnings);
        assert!(validator.warnings.iter().any(|w| w.contains("a combined column has one gender")));
        assert!(validator.warnings.iter().any(|w| w.contains("select as many columns as each other")));
    }
}
