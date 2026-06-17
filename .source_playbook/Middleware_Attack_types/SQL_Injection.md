# SQL Injection (SQLi)

## Description
A SQL injection (SQLi) attack consists of the insertion or "injection" of a SQL query via input data from the client to the application. It is a type of injection attack where SQL commands are injected into data-plane input to affect the execution of predefined SQL commands.

## How it works
SQL injection occurs when:
1. Unintended data enters a program from an untrusted source.
2. The data is used to dynamically construct a SQL query.

The vulnerability exists because SQL often does not make a clear distinction between the control plane and the data plane. By placing meta-characters into data input, an attacker can insert SQL commands that were not originally intended.

## Consequences
- **Confidentiality:** Unauthorized access to sensitive data stored in the database.
- **Authentication:** Bypassing authentication checks to log in as another user.
- **Authorization:** Changing authorization information or permissions.
- **Integrity:** Unauthorized modification or deletion of data.
- **Availability:** Destruction of data or administrative operations (e.g., database shutdown).

## Examples of Attack
### Example: Bypassing Filters
Consider a query: `SELECT * FROM items WHERE owner = 'wiley' AND itemname = 'itemName'`.
If an attacker provides `name' OR 'a'='a` as the item name, the query becomes:
`SELECT * FROM items WHERE owner = 'wiley' AND itemname = 'name' OR 'a'='a';`
Since `'a'='a'` is always true, the database returns all entries in the table, bypassing the owner restriction.

### Example: Arbitrary Command Execution
If an attacker provides `name'); DELETE FROM items; --` as the item name, it may result in:
`SELECT * FROM items WHERE owner = 'hacker' AND itemname = 'name'; DELETE FROM items; --'`
The `--` comments out the remainder of the original query, and the `DELETE` command is executed on the database.

## Prevention
- **Parameterized Queries:** Use prepared statements (parameterization) which are the most effective way to prevent SQLi.
- **Input Validation:** Use allow-lists to validate input.
- **Avoid Deny-listing:** Deny-listing characters is generally ineffective as it is riddled with loopholes.
- **Stored Procedures (with caution):** Stored procedures can help, but they are not a silver bullet and can still be vulnerable if constructed dynamically.

## References
- [OWASP SQL Injection Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/SQL_Injection_Prevention_Cheat_Sheet.html)
- [OWASP Query Parameterization Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Query_Parameterization_Cheat_Sheet.html)
- [OWASP SQL Injection Page](https://owasp.org/www-community/attacks/SQL_Injection)
