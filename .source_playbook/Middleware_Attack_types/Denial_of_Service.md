# Denial of Service (DoS) Overview

## Description
A Denial of Service (DoS) attack aims to make a resource (e.g., website, application, server) unavailable for its intended users. This is achieved by exploiting vulnerabilities related to resource handling, programming logic, or network management. These attacks degrade service quality, cause delays, and lead to complete service interruptions.

## Risk Factors
* **Inadequate Resources**: System architectures not designed to handle high-traffic demands.
* **Non-Technical Motivators**: Strategic, political, or public relations-driven attacks.

## Common DoS Techniques
* **User-Specified Object Allocation**: Allowing users to control the number of objects created on the server (e.g., array size) can lead to memory exhaustion.
* **User Input as Loop Counter**: Allowing users to define loop iterations without bounds checking, forcing the server to perform resource-intensive operations repeatedly.
* **Failure to Release Resources**: Failing to close files, database connections, or free memory (e.g., memory leaks) during exception handling.
* **Buffer Overflows**: In memory-unsafe languages (C/C++), input exceeding buffer capacity causes crashes.
* **Session Storage Bloat**: Storing excessive data in user session objects can consume server memory.
* **Account Locking**: Exploiting account lockout mechanisms (intended as a security defense) to lock out legitimate users by simulating failed logins.

## Prevention & Best Practices
* **Bounds Checking**: Always validate the size of user-supplied inputs before using them for memory allocation or loop counters.
* **Resource Management**: Utilize 'finally' blocks in code to ensure all resources (e.g., files, database connections) are closed regardless of exceptions.
* **Memory Safety**: Use memory-safe languages or rigorous input validation to prevent buffer overflows.
* **Rate Limiting**: Implement rate limiting and other traffic-shaping controls to mitigate the impact of excessive requests.
* **Session Management**: Carefully manage data stored in sessions and set appropriate limits.