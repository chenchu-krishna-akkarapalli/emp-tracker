# Path Traversal (Directory Traversal)

## Description
Path Traversal (also known as directory traversal) is a web security vulnerability that allows an attacker to read arbitrary files on the server that is running an application. This might include application code, configuration files, or sensitive system files (e.g., `/etc/passwd`).

## How it Works
The vulnerability occurs when an application uses user-supplied input to construct a file path without sufficient validation. An attacker can use "dot-dot-slash" (`../`) sequences to navigate out of the intended directory and access files elsewhere on the file system.

[Image of how path traversal exploits file path construction to escape the web root]

### Example
Imagine an application that retrieves a template based on a cookie:
```php
$template = 'blue.php';
if (isset($_COOKIE['TEMPLATE'])) $template = $_COOKIE['TEMPLATE'];
include("/home/users/phpguru/templates/" . $template);
```
An attacker can send a request with a modified cookie:
`Cookie: TEMPLATE=../../../../../../../../../etc/passwd`

The server then attempts to include:
`/home/users/phpguru/templates/../../../../../../../../../etc/passwd`
Which resolves to `/etc/passwd`.

## Common Techniques
* **Dot-Dot-Slash:** Using `../` to climb the directory tree.
* **Encoding:** Attackers may use URL encoding (`%2e%2e%2f`), double URL encoding, or Unicode encoding to bypass simple string-based filters.
* **Null Bytes:** Injecting `%00` to terminate a string and bypass file extension validation.
* **Absolute Paths:** Providing an absolute path (e.g., `/etc/passwd`) instead of a relative one.

## Prevention
1. **Avoid User Input:** The best defense is to avoid passing user-supplied input directly to file system APIs.
2. **Use Indirect References:** Use index values or maps (e.g., `1` for `report.pdf`) instead of actual file names.
3. **Validate and Sanitize:** If user input is necessary, validate it against a strict allow-list of known good values. Never rely on sanitizing dangerous characters (like `../`).
4. **Jailing:** Use mechanisms like `chroot` jails or restrictive container permissions to limit the file system access of the application process.
5. **Normalize:** Normalize input paths before validating to ensure that traversal sequences are resolved.

## References
- [OWASP Path Traversal Page](https://owasp.org/www-community/attacks/Path_Traversal)
- [CWE-22: Improper Limitation of a Pathname to a Restricted Directory](https://cwe.mitre.org/data/definitions/22.html)
