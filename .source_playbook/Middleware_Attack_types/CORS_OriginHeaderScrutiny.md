# CORS OriginHeaderScrutiny

## Introduction
CORS stands for Cross-Origin Resource Sharing. It is a feature offering the possibility for:
* A web application to expose resources to all or restricted domains.
* A web client to make AJAX requests for resources on a domain other than its source domain.

This article focuses on the role of the `Origin` header in the exchange between a web client and a web application.

## The CORS Process
The basic process is composed of the following steps:

### Step 1: Web client sends a request
The web client tells the server its source domain using the HTTP request header `Origin`.

```http
GET /resources/public-data/ HTTP/1.1
Host: bar.other
User-Agent: Mozilla/5.0...
Referer: http://foo.example/examples/access-control/simpleXSInvocation.html
Origin: http://foo.example
```

### Step 2: Web application responds
The web application informs the web client of the allowed domains using the HTTP response header `Access-Control-Allow-Origin`.

```http
HTTP/1.1 200 OK
Content-Type: application/xml
Access-Control-Allow-Origin: *
```
The header can contain either a `*` to indicate that all domains are allowed OR a specified domain to indicate the allowed domain.

### Step 3: Web client processes the response
According to the CORS W3C specification, it is up to the web client (usually a browser) to determine, using the `Access-Control-Allow-Origin` response header, if it is allowed to access the response data.

## Risk
The risk is that a web client can put any value into the `Origin` request HTTP header to force a web application to provide target resource content. In the case of a Browser web client, the header value is managed by the browser, but other "web clients" (like `curl`, `wget`, `Burp Suite`) can be used to change or override the `Origin` header value. For this reason, it is not recommended to use the `Origin` header to authenticate requests as coming from your site.

## Countermeasure
Enable authentication on the resources accessed and require that user/application credentials be passed with the CORS requests. It is not possible to be 100% certain that any request comes from an expected client application, since all information in an HTTP request can be faked.

## Information Links
* [W3C Specification](https://www.w3.org/TR/cors/)
* [Mozilla Wiki](https://wiki.mozilla.org/Security/Origin)
* [Wikipedia - Cross-Origin Resource Sharing](https://en.wikipedia.org/wiki/Cross-origin_resource_sharing)
