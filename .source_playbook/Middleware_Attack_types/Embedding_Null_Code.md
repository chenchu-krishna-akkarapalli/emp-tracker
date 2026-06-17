# Embedding Null Code (NULL Bytes) Overview

## Description
The 'Embedding Null Code' technique exploits applications that fail to properly handle null terminators (`%00`, `[0x00]`). By injecting a null byte, an attacker can prematurely terminate a string, effectively tricking an application or underlying system into ignoring subsequent characters. This can lead to various security bypasses and attacks, including directory traversal, path traversal, SQL injection, and remote code execution.

## How It Works
Many programming languages and systems (particularly those written in C/C++) use the null character to signify the end of a string. If an application's high-level logic (e.g., PHP) checks the extension of a file but passes the full string to a lower-level system function, the system might truncate the path at the null byte while still processing the full original string in ways that circumvent security checks.

## Attack Examples
1. **File System/Path Traversal**: An attacker may bypass file extension checks (e.g., ensuring a file ends in `.htm`) by injecting a null byte: `whatever=../../../etc/passwd%00`. The high-level script might see `.htm` appended, but the underlying OS opens the file at `/etc/passwd`.
2. **Buffer Overflows**: In some ActiveX scenarios (e.g., `pdf.ocx`), an attacker can send a request with a null byte followed by a long string: `GET /file.pdf.pdf%00[long string]`. If the server truncates the path at the null byte to locate the file, but passes the full string to the component, it can trigger a buffer overflow, allowing for memory corruption or arbitrary code execution.

## Prevention & Best Practices
* **Input Validation**: Never trust user input. Sanitize and validate all inputs against expected formats.
* **Avoid Nulls**: Ensure your application logic explicitly handles or disallows null characters in user input.
* **Use Secure APIs**: Utilize modern, high-level APIs that handle strings safely and are not susceptible to null-byte termination issues.
* **Defense in Depth**: Do not rely solely on high-level string checks; perform validation at multiple layers of your application architecture.