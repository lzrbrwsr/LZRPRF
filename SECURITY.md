<!-- VISIBILITY: LZRPRF-OPEN-SOURCE -->
# Reporting a security problem

If you find a way for the browser, a website or a web page to get past lzrprf, we want to know. Examples: a network
address it should refuse, a file outside the browser's folder, a program it should not start, an install without a
valid signature or without your yes. README.md lists the rules lzrprf enforces.

**Report it privately.** Email hello@lzrbrwsr.com with "Security" in the subject. Please don't open a public issue for
something that could be used against people before it is fixed.

**Anything else** can be a public issue: a test that passes when it shouldn't, or a mistake in the README.

Please include:

1. The commit you read and built (`git rev-parse HEAD`).
2. Your macOS build (`sw_vers -buildVersion`) and your Mac's chip.
3. The file and the lines your finding is about.
4. What you did, what you expected and what happened, and the output of `cargo test` if it helps.

Don't send passwords, keys or anyone's personal data.
