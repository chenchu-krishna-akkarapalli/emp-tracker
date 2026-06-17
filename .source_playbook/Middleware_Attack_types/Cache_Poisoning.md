# Cache Poisoning

## Contributors
Weilin Zhong, Rezos

## Description
Web Cache Poisoning is an attack where an attacker sends a crafted request that causes a web server to store a malicious or incorrect response in its cache [cite: 1]. When subsequent users request the same resource, they receive the poisoned cached response, which can lead to attacks like Cross-Site Scripting (XSS), open redirection, or information disclosure [cite: 1].

## Mechanism
Web caches sit between the client and the application server [cite: 1]. They store responses to requests to improve performance and reduce server load [cite: 1]. 

The attack occurs when:
* The cache uses unkeyed inputs (e.g., specific HTTP headers) to construct the cache key [cite: 1].
* The application server reflects the value of these unkeyed inputs in the response [cite: 1].
* The attacker injects malicious input that is reflected in the cached response [cite: 1].

## Risk Factors
* Misconfigured cache headers (e.g., `Vary` header).
* Applications that reflect unkeyed input (like headers) in the HTTP response body [cite: 1].

## Examples
### Reflected XSS via Cache Poisoning
An attacker sends a request with a malicious `X-Forwarded-Host` header. The application reflects this header in the response body. If the cache uses `X-Forwarded-Host` as part of its cache key or ignores it entirely, the server may cache the response containing the malicious XSS payload [cite: 1].

## Related Attacks
* Web Cache Deception
* Cross-Site Scripting (XSS)

## Related Controls
* **Cache Key Normalization:** Ensure that only intended headers and parameters are used in the cache key [cite: 1].
* **Input Validation:** Validate all inputs that are reflected in the response [cite: 1].
* **Use Safe Headers:** Use specific, well-defined headers that are not easily influenced by user input [cite: 1].
