# Direct Dynamic Code Evaluation (Eval Injection) Overview

## Description
Direct Dynamic Code Evaluation, commonly known as **Eval Injection**, occurs when an application processes user-supplied input through an `eval()`-like function without proper validation or sanitization. This allows an attacker to inject arbitrary code, which the application then executes with the same privileges as the underlying web service.

## How It Works
The vulnerability typically arises in handler or dispatch procedures designed to dynamically invoke functions or set variables based on user input. If this input is not strictly validated, an attacker can append malicious commands, which the interpreter then executes alongside the intended logic.

## Risk
Successful exploitation can lead to:
* **Remote Code Execution (RCE)**: Full control over the application process and potentially the underlying operating system.
* **Unauthorized Access**: Manipulation of system resources, file access, or further injection attacks.

## Common Attack Examples
1. **Eval Injection**: Passing crafted input to `eval()` (e.g., `10 ; system("/bin/echo uh-oh");`) to run system commands.
2. **File Injection/Inclusion**: Using user input in `require()` or `include()` calls to load malicious files or execute arbitrary code from remote sources.
3. **Shell Injection**: Exploiting APIs like `system()`, `Runtime.exec()`, or `passthru()` by appending command operators (e.g., `;`, `|`, `&&`) to user input.
4. **Logic Injection**: Using meta-characters (like the Null character `%00`) to manipulate file paths or bypass suffix requirements.

## Prevention & Best Practices
* **Avoid `eval()`**: Do not use dynamic code evaluation functions like `eval()` whenever possible.
* **Strict Input Validation**: Use strict allow-listing for all user-supplied data.
* **Avoid Shell Execution**: Minimize the use of APIs that execute external system commands. If necessary, use safe, built-in library alternatives.
* **Sanitize Input**: Never trust input. Even when using escape functions (like `escapeshellarg()`), treat them as a secondary defense, not a primary security control.