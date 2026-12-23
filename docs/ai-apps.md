# AI apps

Tesseract works with apps that support [MCP](https://modelcontextprotocol.io). Add `https://<your domain>/mcp` to the app, sign in, and choose what it can do.

- **claude.ai and the Claude phone app:** add a custom connector under [Connectors](https://claude.ai/customize/connectors) on claude.ai. If it asks, choose "Sign in now" and "Use Claude's published identity".
- **Claude Code:** run `claude mcp add --transport http --scope user tesseract https://<your domain>/mcp`, then `claude mcp login tesseract`.
- **ChatGPT:** open [Plugins](https://chatgpt.com/plugins) and [add a custom MCP server](https://developers.openai.com/api/docs/guides/developer-mode).
- **Gemini:** open Connected Apps in the settings on [gemini.google.com](https://gemini.google.com) and [add a custom app](https://support.google.com/gemini/answer/17209137). Google offers this in only some countries.
- **Mistral:** add a [custom MCP connector](https://docs.mistral.ai/vibe/work/connectors/mcp-connectors).
- **Apps that cannot sign in:** create an access token under "AI apps" in the settings.

Apps on the web and on phones connect from their company's servers, so your domain must be reachable from the internet over IPv4, without another sign-in in front of it. Apps on your computer only need to reach Tesseract themselves.

## What to ask

- "Where did I put the ladder?"
- "Do I already have a ladder?"
- "Remember that I have two ladders in the garage."
- "One of the ladders is in the attic now."
- "Bring back what I deleted yesterday."

## What an app can do

**What an app finds leaves your server.** The app sends it to the company that runs it, as part of the conversation.

For each app, you choose the workspaces it can use, and whether it can:

- **see photos,** as small copies that do not say where they were taken
- **save** notes and items, and change how many are where
- **change texts** that are saved already
- **delete and restore,** but never delete for good
- **move** things to another workspace, where everyone in it can see them

You can change this under "AI apps" in the settings. To change the workspaces, connect the app again. Removing an app ends its access at once.

**If an app does not know something new after an upgrade,** allow it in the settings and start a new conversation. Some apps keep their list of tools for a while, claude.ai [for hours](https://github.com/anthropics/claude-ai-mcp/issues/45). Removing Tesseract from the app and adding it again can help.
