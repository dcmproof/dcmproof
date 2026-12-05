# Security policy

dcmproof reads files that come from other systems, and its verdict is used as evidence that a conversion lost nothing. A flaw can let a lossy conversion pass as lossless, or let a crafted file crash, hang or exhaust the machine that checks it. Security reports are welcome and handled first.

## Supported versions

Security fixes are released for the latest minor version. Before 1.0.0, upgrade to the latest version to receive them.

## Reporting a vulnerability

**Do not open a public issue.** Report the vulnerability privately through GitHub: [Report a vulnerability](https://github.com/dcmproof/dcmproof/security/advisories/new) (Security tab of the repository).

Please include:

- the crate and its version;
- the input that triggers the problem: a synthetic file, or one from a public test set. **Never a file holding real patient data**, even "anonymized" by hand;
- what happens, what should happen, and the section of the standard when a rule is involved.

## What to expect

- An acknowledgement within 5 working days.
- An assessment within 10 working days and, if the vulnerability is confirmed, a plan for the fix.
- A coordinated disclosure: the fix is released first, then a security advisory is published, crediting you unless you prefer otherwise.

## Scope

Among others:

- a pair of files reported as identical although their pixel values differ, or a loss reported as declared although the converted file does not declare it;
- a fingerprint that two different decoded images share;
- an input that makes dcmproof panic, hang, or use excessive time or memory;
- a vulnerability in a decoder dcmproof depends on, reachable through a DICOM file;
- a problem in the build or the release process that could let a modified crate reach users.
