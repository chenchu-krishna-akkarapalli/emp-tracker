# XPath Injection

## Overview
XPath Injection is a security vulnerability that occurs when an application constructs an XPath query using unsanitized user-supplied input. Since XPath is used to navigate and query XML documents, an attacker can manipulate these queries to bypass authentication, access unauthorized data, or reveal the structure of the underlying XML.

## How it Works
Similar to SQL Injection, the attacker exploits the application's failure to properly validate or escape characters in input fields that are later concatenated into an XPath string.

[Image of an XPath injection attack flow showing manipulation of a directory query]

### Example
If an authentication system uses an XPath query to look up a user:
`//Employee[UserName/text()='USER_INPUT' And Password/text()='PASSWORD_INPUT']`

An attacker could input `blah' or 1=1 or 'a'='a` into the `Username` field.
The query becomes:
`//Employee[UserName/text()='blah' or 1=1 or 'a'='a' And Password/text()='blah']`

Because `1=1` is always true, the query successfully selects the employee node regardless of the password, effectively bypassing authentication.

## Impact
- **Authentication Bypass:** Gaining unauthorized access to sensitive accounts.
- **Information Disclosure:** Accessing the entire XML document, even data not intended for public view.
- **Privilege Escalation:** Elevating rights if the XML document manages user roles and permissions.

## Prevention
1. **Use Precompiled XPath Queries:** This is the most secure method. Precompiled queries are defined before execution, preventing user input from altering the query structure.
2. **Parameterized XPath Queries:** If available, use parameterized interfaces that restrict input to expected domains (e.g., strings or integers), causing invalid inputs to fail.
3. **Escaping/Sanitization:** If you must construct queries dynamically, ensure all single and double quotes are escaped using proper XML character encoding (e.g., replacing `'` with `&apos;`).
4. **Custom Error Pages:** Avoid disclosing database or application structure in error messages, which can help attackers refine their payloads.

## References
- [OWASP XPath Injection Page](https://owasp.org/www-community/attacks/XPATH_Injection)
