# Cross-Site History Manipulation (XSHM) Overview

## Description
Cross-Site History Manipulation (XSHM) is a security breach that violates the Same-Origin Policy (SOP). The SOP is a fundamental security concept in modern browsers designed to prevent web pages from different origins from communicating. XSHM exploits the fact that the client-side browser history object is not properly partitioned on a per-site basis.

## How It Works
XSHM allows an attacker to manipulate the browser's history object to infer information about a user's interactions with other sites. By embedding a target site within an iframe and observing changes to the `history.length` property, an attacker can detect conditional redirects or state changes in the target application.

### Attack Vector Example
1. Create an `IFRAME` with the `src` set to a target page (e.g., a "Not Found" page).
2. Record the current `history.length`.
3. Change the `src` of the `IFRAME` to a sensitive page (e.g., a search query with specific parameters).
4. If the `history.length` remains unchanged, the application has performed a redirection (e.g., to a "Not Found" page), indicating the search result was empty.

## Consequences
Manipulating the browser history can lead to several security impacts:
* **SOP Compromise**: Circumvention of origin-based security boundaries.
* **Confidentiality Loss**: Inference of sensitive data (e.g., salary, login status).
* **User Tracking**: Tracking user activity across different sites.
* **Bi-directional CSRF**: Enabling more powerful Cross-Site Request Forgery attacks.

## Common Attack Scenarios
* **Login Detection**: Identifying if a user is logged into a specific service.
* **Resource Mapping**: Mapping available resources on an internal network.
* **Information Inference**: Extracting data from private search results based on conditional redirects.

## Prevention
* Ensure that applications do not reveal sensitive information or state through conditional redirects.
* Be aware that while browsers have evolved to mitigate some of these techniques, XSHM remains a relevant concept for understanding how client-side state can be exploited to bypass security controls.