# Reflected DOM Injection

## Description
Reflected DOM Injection (RDI) is a specialized form of Stored Cross-Site Scripting (XSS). Unlike traditional reflected XSS, where the payload is reflected directly in an HTTP response, RDI occurs when an application retrieves data that originated from an attacker (often via a search engine or crawler) and renders it insecurely on the client-side DOM.

## How the Attack Works
1. **Crawling/Storage:** A crawler (or search engine) visits an attacker-controlled page containing a malicious payload and stores this data in its persistent storage (e.g., a database).
2. **Retrieval:** A victim visits a target application that uses this stored data (e.g., a "cached" page, a translation service, or a content aggregator).
3. **Execution:** The application retrieves the malicious data and, due to a failure to neutralize it before rendering, executes the payload as active JavaScript within the victim's browser context.

## Key Factors
* **Improper Validation:** The primary cause is the lack of proper output escaping or sanitization when rendering data that originated from untrusted third-party sources.
* **Context:** The attack exploits the trust between the application and the crawler/third-party data source.
* **Evolution:** This attack is a "next-generation" XSS variant that targets the way web applications process and display data fetched from search indices or other cached resources.

## Historical Examples
* Researchers Daniel Chechik and Anat Davidi demonstrated this vulnerability using services like Google Translate and Yahoo! cached page results at DEF CON 21.

## Mitigation
* **Output Escaping:** Always neutralize untrusted data before it is rendered on the DOM.
* **Context-Aware Security:** Treat data retrieved from third-party sources (like search caches) as untrusted, regardless of the perceived reliability of the source.
* **Sandboxing:** Utilize secure JavaScript sandboxing techniques to prevent execution of unexpected scripts.
* **Prevention Guidance:** Refer to the [OWASP DOM-based XSS Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/DOM_based_XSS_Prevention_Cheat_Sheet.html).

## References
- [OWASP Reflected DOM Injection](https://owasp.org/www-community/attacks/Reflected_DOM_Injection)
- [DOM-based XSS Prevention Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/DOM_based_XSS_Prevention_Cheat_Sheet.html)
