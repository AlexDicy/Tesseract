<img src="web/public/icon-192.png" alt="Tesseract logo" width="96">

# Tesseract

The mind palace: tell it things in plain words, and find them again in plain words.

- **Notes.** Save "The spare keys are with the neighbour on the second floor", then ask "who can let me in if I'm locked out?"
- **Things you own.** Photograph a tool and say where it is. "Something hard to smash these nuts" finds the hammer, how many you have, and the shelf it is on.
- **AI apps.** Claude and other apps that support [MCP](https://modelcontextprotocol.io) can search and save for you.
- **On your phone.** Install it as a web app, and search and save without a signal.

Tesseract runs on your own server, such as a home NAS, and needs no cloud AI service. Several people can use it, each with their own workspaces.

## Install

You need Docker on a 64-bit Intel, AMD or ARM machine, and a domain with HTTPS that passes requests on to port 8080. Passkeys only work on the domain they were created for, so choose one that will stay. In a new folder, with your own address and name:

```sh
curl -O https://raw.githubusercontent.com/AlexDicy/Tesseract/main/compose.yaml
echo "TESSERACT_WEB_ADDRESS=https://tesseract.example" > .env
docker compose up --detach
docker compose exec tesseract tesseract user add ada
```

The last command prints a link that signs you in. You can then invite others from the settings.

[Running Tesseract](docs/running.md) covers all settings, sign-in with Google, PostgreSQL, and running it without Docker.

## Upgrade

```sh
docker compose pull && docker compose up --detach
```

This installs every new version up to the next major one, such as 2.0. Its [release notes](https://github.com/AlexDicy/Tesseract/releases) will say what to do.

## Back up

Tesseract copies its SQLite database to the `backups` volume every day. **Photos and PostgreSQL are not included**, so [back them up yourself](docs/running.md#backups).

## Connect an AI app

Add `https://<your domain>/mcp` to the app as a custom connector or MCP server, sign in, and choose what it can do. What an app finds is sent to the company that runs it. [AI apps](docs/ai-apps.md) has the steps for Claude, ChatGPT, Gemini and Mistral.

## More

- [Architecture](docs/architecture.md)
- [API](docs/api.md)
- [Export format](docs/export-format.md)
- [Development](docs/development.md)
