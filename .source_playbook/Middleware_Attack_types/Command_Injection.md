# Command Injection

## Contributors
Weilin Zhong
Contributor(s): kingthorin, Andrew Smith, Prasun Srivastav

## Description
Command Injection is an attack in which the goal is to execute arbitrary commands on the host operating system via a vulnerable application [cite: 1]. Command injection attacks are possible when an application passes unsafe user-supplied data (forms, cookies, HTTP headers, etc.) to a system shell [cite: 1]. 

In this attack, the attacker-supplied operating system commands are usually executed with the privileges of the vulnerable application [cite: 1].

## Mechanism
The vulnerability arises when the application:
* Calls system commands using functions like `system()`, `exec()`, or `shell_exec()` in languages like PHP, Python, or C [cite: 1].
* Includes unsanitized user input directly into these command strings [cite: 1].

For example, an application might use `system("ls " + userInput)` to list files in a user-provided directory [cite: 1]. If the user provides `dir; rm -rf /`, the application executes both `ls dir` and `rm -rf /` [cite: 1].

## Risks and Impacts
* **Remote Code Execution (RCE):** Complete compromise of the application or the entire server [cite: 1].
* **Data Exfiltration:** Accessing and stealing sensitive files stored on the server [cite: 1].
* **System Disruption:** Deleting files, stopping services, or causing a Denial of Service (DoS) [cite: 1].

## Remediation and Mitigation
* **Avoid System Calls:** Whenever possible, use built-in language APIs to perform tasks (e.g., use `os.listdir()` in Python instead of `system("ls")`) [cite: 1].
* **Parameterized APIs:** If system calls are unavoidable, use functions that do not invoke a shell (like `execve()` in C or passing arguments as a list in Python’s `subprocess.run()`) to prevent shell interpretation of metacharacters [cite: 1].
* **Strict Input Validation:** Use allow-lists to strictly validate user input against expected patterns (e.g., only allowing alphanumeric filenames) [cite: 1].
* **Least Privilege:** Run the application with the lowest possible privileges to minimize the impact of a potential exploit [cite: 1].

## Related Attacks
* Code Injection
* SQL Injection

## References
* [OWASP Injection Prevention Cheat Sheet](https://owasp.org/www-project-cheat-sheets/cheatsheets/Injection_Prevention_Cheat_Sheet.html)
