# Buffer Overflow Attack

## Description
A buffer overflow condition exists when a program attempts to put more data in a buffer than it can hold or when a program attempts to put data in a memory area past a buffer. In this case, a buffer is a sequential section of memory allocated to contain anything from a character string to an array of integers. Writing outside the bounds of a block of allocated memory can corrupt data, crash the program, or cause the execution of malicious code.

Buffer overflows can occur in a variety of programming languages. C and C++ are the most vulnerable, as they have no built-in protection against accessing or overwriting data in any part of memory and do not automatically check that data written to an array (the built-in buffer type) is within the bounds of that array.

When a buffer overflow occurs, it can trigger a number of different behaviors:
* **Crash:** The program halts or causes a segmentation fault.
* **Data Corruption:** Variables adjacent to the buffer may be modified, leading to unexpected behavior.
* **Code Execution:** If the overflow overwrites a return address or function pointer, the attacker can redirect the execution flow to execute malicious code (shellcode) injected into the buffer.

## Risk Factors
* Languages like C and C++ that lack memory safety are highly susceptible.
* Lack of boundary checking on user input.
* Use of unsafe standard library functions (e.g., `strcpy`, `sprintf`, `gets`).

## Examples

### Example 1: Basic Buffer Overflow
Consider a simple C program that takes user input and stores it in a buffer:

```c
#include <stdio.h>
#include <string.h>

void vulnerable_function(char *input) {
    char buffer[64];
    // VULNERABLE: strcpy does not check the length of 'input'
    strcpy(buffer, input);
}

int main(int argc, char **argv) {
    if (argc > 1) {
        vulnerable_function(argv[1]);
    }
    return 0;
}
```

If the user provides an argument that is larger than 64 bytes, `strcpy` will continue writing past the end of `buffer`, overwriting whatever is next in memory (which could include the saved frame pointer and the return address).

### Example 2: Exploitation
If the attacker inputs carefully crafted data, they can overwrite the return address with the address of the `buffer` itself. If the beginning of the `buffer` contains executable machine code (shellcode), the program will execute it when `vulnerable_function` returns.

## Related Threat Agents
* External attackers seeking Remote Code Execution (RCE).
* Local attackers seeking Privilege Escalation (e.g., via SetUID programs).

## Related Attacks
* Buffer Overflow via Environment Variables
* Format String Attack
* Denial of Service

## Related Vulnerabilities
* Improper Restriction of Operations within the Bounds of a Memory Buffer (CWE-119)
* Stack-based Buffer Overflow (CWE-121)
* Heap-based Buffer Overflow (CWE-122)

## Related Controls
* **Use Safe Functions:** Replace `strcpy` with `strncpy`, `sprintf` with `snprintf`, etc.
* **Language Choice:** Use memory-safe languages like Java, Python, Rust, or Go where possible.
* **Compiler Protections:** Enable Stack Canaries (e.g., `-fstack-protector`), Address Space Layout Randomization (ASLR), and Data Execution Prevention (DEP/NX).
