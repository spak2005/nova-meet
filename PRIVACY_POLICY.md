# Nova privacy policy

*Last updated: the current release.*

Nova is a local-first meeting assistant. Most of what the app does happens on your device and never leaves it. Two specific post-meeting features optionally call an OpenAI-backed proxy; those are documented explicitly below so you can decide whether to use them.

## What stays on your device

- **Audio capture** — microphone and system audio, continuously, during a recording.
- **Audio recordings** — the final mixed file written to `~/Movies/nova-recordings` (macOS), `~/Music/nova-recordings` (Windows), or `~/Documents/nova-recordings` (Linux), overridable in preferences.
- **Whisper transcription** — performed entirely in-process by Whisper.cpp running on your CPU or GPU. Whisper models are downloaded once from Hugging Face on first use and cached locally.
- **Transcripts, meeting titles, checkpoints, and follow-up drafts** — stored in a local SQLite database at `~/Library/Application Support/Nova/` (macOS), `%APPDATA%\Nova\` (Windows), or `~/.config/Nova/` (Linux).
- **Settings, audio preferences, recording metadata** — local SQLite.

None of the above is transmitted to Nova, its authors, or any third party.

## Optional network traffic

### Checkpoints and drafted follow-ups (opt-in)

Nova can generate structured meeting checkpoints and a drafted follow-up email at the end of a meeting. Because small local models don't yet match frontier models on this task, these two features call an OpenAI-backed proxy ([backend/](backend/) in this repo, deployed as `vra-agent-backend`).

What is sent when you use these features:

- `meetingId` — an opaque identifier the server does not interpret
- `title` — the meeting title you provided
- `transcript` — the text transcript of the meeting

What is **not** sent:

- Audio of any kind
- Raw recording files
- Account information, user identifiers, device identifiers
- Any data from meetings you did not explicitly generate checkpoints or follow-ups for

The proxy is **stateless**: it validates a bearer token, checks rate limits, forwards the request to OpenAI, and returns the model's structured response. It does not persist transcripts, meeting titles, or drafts. See [backend/README.md](backend/README.md) for the full contract.

Defense in depth: both the desktop client and the proxy run a local quality heuristic that short-circuits obviously empty or hallucinated transcripts before any network call is made.

### How to avoid the proxy entirely

- Don't use the Checkpoints or Follow-up features.
- Build Nova from source without `VRA_AGENT_BACKEND_URL` / `VRA_AGENT_API_SECRET` set — the affected features then fail at call time and the rest of the app continues to work normally.

### Third-party policies

When you use the checkpoints / follow-up features, your transcript is processed by OpenAI under OpenAI's terms. Review [OpenAI's privacy policy](https://openai.com/policies/privacy-policy) for details on their handling.

### Crash reporting, telemetry, analytics

Nova ships with none of these. The binary does not phone home, does not collect usage statistics, and does not send crash dumps.

## Your data, your control

- **Access** — all data is readable on disk at the paths listed above.
- **Export** — transcripts and meeting metadata can be exported from inside the app.
- **Delete** — delete a meeting inside the app, or remove the SQLite database and the `nova-recordings` folder.
- **Own** — you own all recordings, transcripts, and derived artifacts. MIT-licensed source means you can inspect, fork, and run your own build.

## Security

- Data is stored using standard filesystem permissions for your user account.
- No sensitive recording data is transmitted in the local-only flow.
- For the proxy flow, requests travel over HTTPS and are gated by a shared bearer token baked into the desktop binary at build time.

## Changes to this policy

Material changes will be documented in this file, in release notes, and when relevant surfaced in the app.

## Contact

- **Issues**: file a GitHub issue in this repository.

## Open source

Nova is MIT-licensed. You can read the full source, modify data handling to fit your requirements, and deploy your own proxy if you want to replace OpenAI with another provider — the endpoint contract is documented in [backend/README.md](backend/README.md).
