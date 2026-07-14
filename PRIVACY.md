# Privacy

Veyxis does not include analytics, telemetry, advertising, cloud synchronization, or account marketplaces.

All operational state is stored locally. Credential conversion runs offline and its input/output is not written to the database or application logs. API keys, tokens, cookies, proxy passwords, controller secrets, and subscription URLs are excluded from SQLite and must be redacted from logs and errors.

The application may access upstream release services only when update checks are implemented and enabled. Downloads and installation always remain separate user-visible actions according to the technical plan.
