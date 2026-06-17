# Cross-Site Tracing (XST) Overview

## Description
A Cross-Site Tracing (XST) attack is a security technique that leverages Cross-Site Scripting (XSS) in conjunction with the HTTP `TRACE` or `TRACK` methods. The primary goal of an XST attack is to bypass security measures such as the `HttpOnly` flag on cookies, allowing an attacker to steal session credentials.

## How It Works
1. **The Role of TRACE/TRACK**: The `TRACE` method (defined in RFC 2616) is designed for diagnostic purposes. It instructs the web server to reflect the received request back to the client, including any headers sent with the request (like `Cookie` or `Authorization`).
2. **Bypassing HttpOnly**: Microsoft introduced the `HttpOnly` cookie flag to prevent client-side JavaScript from accessing cookies (which is a common target for session hijacking).
3. **The Attack**: Since the `TRACE` method reflects back all headers, an attacker can use XSS to send a `TRACE` request to the server. The server, in its response, includes the sensitive headers (including `HttpOnly` cookies). The attacker’s script can then read these headers from the response and exfiltrate them.

## Mitigation
* **Disable TRACE/TRACK**: The most effective defense is to disable these methods on all web servers.
    * **Apache**: Set `TraceEnable off` in the main configuration file and restart the server.
* **Modern Browser Protections**: Most modern browsers have restricted the use of the `TRACE` method within `XMLHttpRequest` to mitigate XST.

## Related Attacks
* **Cross-Site Scripting (XSS)**: XST is typically dependent on an underlying XSS vulnerability to execute the malicious script that triggers the `TRACE` request.
