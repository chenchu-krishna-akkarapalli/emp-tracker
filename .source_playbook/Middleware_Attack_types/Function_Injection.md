# Function Injection

## Overview
Function Injection is a type of injection attack where an attacker inserts arbitrary function names, often accompanied by parameters, into an application to be executed. If successful, the attacker can execute built-in or user-defined functions, potentially leading to Remote Code Execution (RCE).

## How it Works
The vulnerability arises when an application takes user-supplied input (e.g., from a GET/POST request) and treats it as a function name to be executed.

### Simple Example (PHP)
If an application contains code like:
```php
<?php
$action = $_GET['action'];
$action();
?>
```
An attacker could pass `phpinfo` as the `action` parameter to execute the `phpinfo()` function:
`http://testsite.com/index.php?action=phpinfo`

### Dangerous Example (RCE)
If the application also passes arguments to the injected function:
```php
<?php
$action = $_GET['action'];
$pageid = $_GET['pageid'];
$action($pageid);
?>
```
An attacker can trigger system-level commands by passing the `system` function:
`http://testsite.com/index.php?action=system&pageid=ls`

## Impact
- **Loss of Confidentiality/Integrity/Availability:** Depending on the function executed.
- **Remote Code Execution (RCE):** By leveraging functions that interact with the underlying operating system.
- **Accountability Loss:** Attackers can perform unauthorized actions as the application process.

## Prevention
- **Input Validation:** Never trust user input to determine which function to execute. Use an allow-list of permitted function names.
- **Avoid Dynamic Execution:** Do not use functions like `call_user_func` or dynamic variable execution (`$var()`) with untrusted data.
- **Canonicalization:** Ensure input is properly sanitized and resolved to its canonical form before processing.

## References
- [OWASP Function Injection Page](https://owasp.org/www-community/attacks/Function_Injection)
