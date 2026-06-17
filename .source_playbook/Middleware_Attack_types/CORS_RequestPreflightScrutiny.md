# CORS RequestPreflightScrutiny

## Introduction
CORS (Cross-Origin Resource Sharing) is a feature that allows:
* A web application to expose resources to all or restricted domains.
* A web client to make AJAX requests for resources on a domain other than its source domain.

This article focuses on the HTTP Request Preflight feature proposed by the CORS W3C specification and how to set up a protection mechanism on the web application side to ensure that CORS HTTP requests do not bypass the preflight process.

## Risk
The request preflight process is intended to ensure that an HTTP request will not have an adverse impact on data by using a preliminary request where the browser describes the final HTTP request it intends to send.

The main risk for web applications is that the request preflight process is managed entirely on the client side (by the browser). There is no inherent guarantee that the browser will strictly follow the preflight protocol. A user can create/send a "complex" HTTP request (using tools like `curl`, `ZAP`, `Burp Suite`) without first sending the preflight request, thereby bypassing the security checks intended to protect the data.

## Countermeasure
To mitigate this, the Request Preflight process compliance must be enforced on the server side. A recommended approach is to use a server-side filter (e.g., a JEE Web Filter) to check every CORS request:

1. **Step 1:** Determine the type of the incoming request.
2. **Step 2:** Process the request according to its type, using a temporary cache to store and track the preflight state.

### Implementation Concept
The server-side filter should:
* Identify if an incoming request is a preflight (`OPTIONS`), a "complex" request requiring preflight, or a "simple" request.
* For preflight requests, cache the expected method, headers, and origin.
* For subsequent complex requests, verify that the request matches the data stored in the cache. If no matching entry exists, reject the request (e.g., with an `HTTP 403 Forbidden` response).

## Information Links
* [W3C CORS Specification](https://www.w3.org/TR/cors/)
* [Mozilla Developer Network - CORS](https://developer.mozilla.org/en-US/docs/Web/HTTP/CORS)
* [Wikipedia - Cross-Origin Resource Sharing](https://en.wikipedia.org/wiki/Cross-origin_resource_sharing)
