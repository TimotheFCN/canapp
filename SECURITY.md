# Security

Canapp holds subscription logins and decides who may watch what, so security
problems matter even in early development.

## Reporting a vulnerability

Please do not open a public issue. Report it privately through GitHub: in the
**Security** tab of the repository, choose **Report a vulnerability**. Say what
an attacker can do, and how to reproduce it.

You will get an answer within a week. Once a fix is published, the report is
made public with credit to you, unless you prefer otherwise.

## What is in scope

- Reaching the API, a stream or another account's data without the right
  sign-in, profile or PIN.
- Reading subscription logins or the TMDB key through the server or its API.
- Making the server open an address it should not (only the administrator adds
  sources, for this reason).

How Canapp protects accounts and logins is described in
[Accounts](docs/accounts.md) and [Sources and catalogue](docs/catalogue.md#privacy).
Running Canapp on the open internet is not supported yet: keep it on a private
network.
