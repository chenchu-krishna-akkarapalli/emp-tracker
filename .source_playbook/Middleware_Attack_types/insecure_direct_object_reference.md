# Insecure Direct Object Reference (IDOR)

## Overview
Insecure Direct Object Reference (IDOR) is a type of access control vulnerability that occurs when an application exposes internal object references (such as database keys, file names, or record IDs) and fails to verify that the requesting user is authorized to access the referenced object.

IDOR is classified under **Broken Access Control** in the OWASP Top 10.

## How it Works
Web applications often use predictable values to retrieve data. For example: `https://example.com/api/users/123/profile`. 

If the server only checks if the user is logged in but fails to verify if user 123 *belongs* to the currently authenticated session, an attacker can change the URL to `https://example.com/api/users/124/profile` to view data they are not authorized to access.

[Image of an IDOR attack scenario: Attacker changing a user ID in a URL parameter to access another user's private data]

## Common Vectors
* **URL Path Parameters:** `/invoices/1042` to `/invoices/1043`
* **Query String Parameters:** `?order_id=7001` to `?order_id=7002`
* **Request Body Fields:** JSON/Form data with object IDs.
* **File References:** `?file=report_user1.pdf` to `?file=report_user2.pdf`

## Key Consequences
* **Unauthorized Data Access:** Accessing sensitive user records, financial documents, or internal system data.
* **Unauthorized Data Modification:** Modifying records belonging to other users.

## Prevention
1. **Enforce Server-Side Authorization:** Every request that accesses an object must verify that the user has permission to access that *specific* object. Do not rely solely on authentication.
2. **Use Indirect References:** Map internal database IDs to random, non-sequential session-specific values (though this is "defense in depth" and does not replace authorization).
3. **Use UUIDs:** Using random identifiers like UUIDs makes enumeration more difficult, though it is still not a substitute for strict access control.
4. **Data Layer Validation:** Centralize authorization logic to ensure that every query filters data based on the current user's ownership or permissions (e.g., `SELECT * FROM orders WHERE user_id = :current_user`).

## References
- [OWASP Top 10 A01:2025 - Broken Access Control](https://owasp.org/Top10/2025/A01_2025-Broken_Access_Control/index.html)
- [OWASP Testing Guide: Testing for IDOR](https://owasp.org/www-project-web-security-testing-guide/latest/4-Web_Application_Security_Testing/05-Authorization_Testing/04-Testing_for_Insecure_Direct_Object_References)
