# Code Injection

## Contributors
Weilin Zhong, Rezos
Contributor(s): kingthorin, Andrew Smith, Prasun Srivastav

## Description
Code Injection is a security vulnerability that occurs when an application processes untrusted data by executing it as code [cite: 1]. The attacker’s primary goal is to inject and execute their own code into the application's execution environment [cite: 1].

This differs from other injection attacks (like SQL Injection) because the injected code is typically executed by the application's interpreter or the underlying system rather than a database engine [cite: 1].

## Mechanism
The vulnerability arises when the application:
* Takes unsanitized input from the user (e.g., HTTP headers, query parameters, form fields) [cite: 1].
* Passes this input to a function or interface that executes code, such as `eval()`, `exec()`, or a system shell [cite: 1].

## Risks and Impacts
Successful exploitation can lead to:
* **Remote Code Execution (RCE):** The attacker gains complete control over the application's execution environment [cite: 1].
* **Information Disclosure:** The attacker can access sensitive data, configuration files, or internal resources [cite: 1].
* **System Compromise:** If the application runs with elevated privileges, the attacker may gain unauthorized access to the underlying server [cite: 1].

## Remediation and Mitigation
To prevent Code Injection, prioritize the following controls:
* **Avoid Execution Functions:** Never pass untrusted user input to dangerous functions like `eval()`, `exec()`, `system()`, or their equivalents in the language you are using [cite: 1].
* **Input Validation:** Use strict allow-lists (white-lists) to validate all user-supplied data [cite: 1].
* **Use APIs/Libraries:** Utilize safer APIs or language-specific libraries that achieve the required functionality without needing to execute dynamic code [cite: 1].
* **Least Privilege:** Run the application with the minimum necessary privileges to limit the potential impact of an successful compromise [cite: 1].

## Related Attacks
* OS Command Injection
* SQL Injection
* Cross-Site Scripting (XSS)

## References
* [OWASP Injection Prevention Cheat Sheet](https://owasp.org/www-project-cheat-sheets/cheatsheets/Injection_Prevention_Cheat_Sheet.html)
