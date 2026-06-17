# LDAP Injection

## Description
LDAP (Lightweight Directory Access Protocol) Injection is a web security vulnerability that occurs when an application constructs LDAP queries using unsanitized user input. By manipulating this input, an attacker can modify the structure of the LDAP query to bypass authentication, retrieve unauthorized information, or modify the contents of the LDAP directory tree.

## How it Works
Similar to SQL Injection, the attacker exploits the application's failure to properly validate or escape characters in input fields that are later used in an LDAP filter.

[Image of an LDAP injection attack flow showing how manipulated input changes the directory query]

### Conceptual Example
If an application uses an LDAP query like this to verify a user:
`(&(user=USER_INPUT)(password=PASSWORD_INPUT))`

An attacker might provide the following as their username:
`admin)(|(&`

The resulting query becomes:
`(&(user=admin)(|(&)(password=PASSWORD_INPUT))`

This alteration can cause the LDAP server to return a successful match for the "admin" user without requiring a valid password, effectively bypassing authentication.

## Impact
* **Authentication Bypass:** Gaining access to protected accounts.
* **Information Disclosure:** Retrieving sensitive directory data (e.g., user emails, organizational structures).
* **Data Modification:** Altering entries within the LDAP directory if the application permissions allow for it.

## Prevention
1. **Input Validation:** Use strict allow-lists to ensure user input contains only expected characters.
2. **Escaping:** Always escape user input before including it in an LDAP query. Use appropriate libraries provided by the language or framework that are specifically designed for LDAP sanitization.
3. **Use Parameterized Queries:** If the LDAP library supports it, use parameterized interfaces rather than building queries via string concatenation.
4. **Principle of Least Privilege:** Configure the LDAP account used by the web application with the minimum necessary permissions to perform its required tasks.

## References
- [OWASP LDAP Injection Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/LDAP_Injection_Prevention_Cheat_Sheet.html)
- [OWASP LDAP Injection Page](https://owasp.org/www-community/attacks/LDAP_Injection)
