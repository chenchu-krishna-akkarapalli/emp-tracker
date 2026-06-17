# Execution After Redirect (EAR) Overview

## Description
Execution After Redirect (EAR) is a vulnerability that occurs when a web application performs a redirect but continues to execute the remaining code in the script [cite: 10]. Attackers can exploit this if the subsequent code contains logic that should have been protected by the redirect [cite: 10].

## How It Works
1. **Redirection Logic**: An application checks for a condition (e.g., user authentication) and performs a redirect if the condition fails [cite: 10].
2. **Execution Flow**: In some environments, calling a redirect function (like `sendRedirect()` in Java or `header("Location: ...")` in PHP) does not automatically terminate script execution [cite: 10].
3. **Bypass**: If the script continues to execute, an attacker may be able to access sensitive pages or execute unauthorized actions that were intended to be blocked by the redirect [cite: 10].

## Prevention & Best Practices
* **Terminate Execution**: Always ensure that the script execution is explicitly terminated immediately after issuing a redirect command [cite: 10].
* **Use Built-in Functions**: In languages where possible, use frameworks or built-in functions that automatically exit or stop script execution upon a redirect [cite: 10].
* **Secure Coding Standards**: Implement strict code reviews to identify and remediate potential EAR vulnerabilities [cite: 10].