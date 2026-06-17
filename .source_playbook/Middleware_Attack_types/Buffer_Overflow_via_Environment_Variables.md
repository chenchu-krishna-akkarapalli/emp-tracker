# Buffer Overflow via Environment Variables (Python/FastAPI Context)

## Description
This attack pattern involves causing a buffer overflow through manipulation of environment variables. 

**Important Python Context:** Python is a memory-safe language. Native Python code does not suffer from traditional buffer overflows (segmentation faults) caused by writing past buffer boundaries. However, a **Python/FastAPI application can act as the attack vector** if it takes untrusted user input, assigns it to an environment variable, and then executes a vulnerable native C/C++ binary (or loads a vulnerable shared library via `ctypes`/`cffi`).

The following conditions must be met to conduct a successful attack in a modern web stack:
1. The web application (e.g., FastAPI) accepts untrusted user input (headers, query parameters, body).
2. The application passes this input into the environment variables of a subprocess or system call.
3. The executed subprocess is a native application (e.g., written in C/C++) that does not properly validate the boundaries of the environment variable before copying it to a fixed-size buffer.

The attacker leverages the buffer overflow in the underlying C library/binary to inject maliciously crafted code in an attempt to execute a privileged command on the target server hosting the FastAPI application.

## Examples

### Example 1: FastAPI wrapping a vulnerable C process

First, consider the vulnerable C program (`vulnerable_app.c`) that the server relies on for some internal process:

```c
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    char *ptr_h;
    char h[64];

    // Grabbing the environment variable
    ptr_h = getenv("HOME");
    if(ptr_h != NULL) {
        // VULNERABILITY: No bounds checking on ptr_h length before copying into 64-byte h array
        sprintf(h, "Your home directory is: %s !", ptr_h);
        printf("%s\n", h);
    }
    return 0;
}
```

Now, consider a **FastAPI application** that acts as the entry point. The developer allows users to specify their custom home directory via an HTTP header, which the Python script then passes to the C program environment:

```python
# main.py
from fastapi import FastAPI, Header, HTTPException
import subprocess
import os

app = FastAPI()

@app.get("/system_status")
def get_status(user_home: str = Header(default="/home/default")):
    '''
    Endpoint that calls a legacy system binary.
    It takes the user_home header and passes it as an environment variable.
    '''
    
    # 1. Create a copy of the current environment variables
    env = os.environ.copy()
    
    # 2. Assign the untrusted HTTP header to the environment variable
    env["HOME"] = user_home

    try:
        # 3. Call the vulnerable C program using subprocess
        result = subprocess.run(
            ["./vulnerable_app"], 
            env=env, 
            capture_output=True, 
            text=True
        )
        return {"output": result.stdout}
    except Exception as e:
        raise HTTPException(status_code=500, detail="Subprocess failed.")
```

**Common program execution:**
A normal user sends a standard request:
```bash
curl -H "user-home: /home/alice" http://localhost:8000/system_status

# Response:
# {"output": "Your home directory is: /home/alice !\n"}
```

**The Attack:**
An attacker sends an excessively large string (e.g., 128 'A' characters) in the `user-home` header to overflow the buffer in the underlying C application.

```bash
curl -H "user-home: AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" http://localhost:8000/system_status
```

When the FastAPI app runs the subprocess, a message is copied to the buffer `h[64]`, which has a length of 156 bytes. The C program ends with a **memory segmentation fault**, and the buffer `h[]` is overwritten. 

Because the Python application acts as the proxy, the attacker can successfully exploit the underlying C binary remotely over HTTP, potentially leading to Remote Code Execution (RCE) on the server.

## Related Controls
* **Sanitize Inputs:** The FastAPI application should rigorously validate and sanitize all headers, parameters, and payloads before passing them to the OS.
* **Avoid Passing Raw Input to Env Vars:** Do not directly map HTTP inputs to environment variables or system commands.
* **Rewrite Legacy Code:** Replace vulnerable C binaries with memory-safe equivalents (e.g., rewriting the logic directly in Python or Rust).
