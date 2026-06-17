
# Cross-Site Scripting (XSS) Overview

## Description
Cross-Site Scripting (XSS) attacks are a type of injection where malicious scripts are injected into benign and trusted websites. They occur when an application includes untrusted data in a web page without proper validation or escaping.

## Types of XSS
1. **Reflected XSS (Non-Persistent/Type-I)**: The script is "reflected" off the web server (e.g., in an error message or search result). Delivered via links or email.
2. **Stored XSS (Persistent/Type-II)**: The script is permanently stored on the server (e.g., in a database, forum, comment field). It executes when a victim views the stored data.
3. **DOM-based XSS**: A subset of Client-side XSS where the vulnerability exists in the client-side code rather than server-side code.
4. **Blind XSS**: A form of persistent XSS where the payload is executed in an environment the attacker cannot directly see (e.g., administrative backends).

## Attack Consequences
* Session Hijacking (stealing cookies).
* Redirecting users to malicious sites.
* Modifying page content.
* Disclosing sensitive user information.
* Performing unauthorized actions on behalf of the user.

## Common Vectors
* `<script>` tags.
* HTML attributes like `onmouseover`, `onerror`, `onload`.
* Encoded URI schemes (e.g., `javascript:alert(...)`).
* Base64 encoded scripts in `META` tags.

## Prevention
* **Input Validation**: Validate all user-supplied data.
* **Output Encoding**: Escape output before rendering in the browser.
* **Disable HTTP TRACE**: Prevent cookie theft via trace calls.
* **Security Libraries**: Use OWASP ESAPI or similar security frameworks.
