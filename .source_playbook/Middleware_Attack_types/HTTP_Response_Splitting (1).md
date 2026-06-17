# HTTP Response Splitting

## Overview
HTTP Response Splitting is a web security vulnerability that occurs when an application includes untrusted data in an HTTP response header without proper validation. By injecting Carriage Return (CR, `` or `%0d`) and Line Feed (LF, `
` or `%0a`) characters, an attacker can manipulate the structure of the HTTP response.

## How it Works
The attack exploits the way HTTP servers and clients interpret the header/body separator (`

`). By injecting these characters, the attacker can:
1. Terminate the current header prematurely.
2. Inject new, malicious headers.
3. Inject an entire second "imposter" HTTP response that the browser will process instead of the original one.

[Image of an HTTP response splitting attack flow: original header modified to inject a second response]

## Why it is Dangerous
The ability to construct arbitrary HTTP responses enables several severe downstream attacks:
* **Cross-Site Scripting (XSS):** Injecting malicious scripts into the imposter response body.
* **Cache Poisoning:** Forcing web caches to store the malicious imposter response, affecting subsequent users.
* **Cross-User Defacement:** Altering the content displayed to other users.
* **Page Hijacking:** Directing users to unauthorized content or harvesting credentials.

## Example
If an application sets a cookie using unvalidated input:
`Set-Cookie: author=Jane Smith`

An attacker might submit:
`Wiley Hacker
Content-Length: 999

<html>...malicious content...</html>`

The resulting response is split into two, causing the browser to render the attacker's injected content while the legitimate response is ignored.

## Prevention
1. **Input Validation:** Reject any input containing CR or LF characters.
2. **Use Secure Frameworks:** Most modern application servers and frameworks automatically detect and block header injection attempts. Ensure your environment is patched and up-to-date.
3. **Avoid Unvalidated Data in Headers:** Never include raw user-supplied data in HTTP response headers. If you must, strictly sanitize or encode it to remove control characters.

## References
- [OWASP HTTP Response Splitting Page](https://owasp.org/www-community/attacks/HTTP_Response_Splitting)
