-- Topic: External Variable
-- Source: test_external.सं

SELECT title, price
FROM books
WHERE price > ?1;
