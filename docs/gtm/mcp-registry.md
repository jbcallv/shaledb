# Publishing ShaleDB to the Official MCP Registry & Directories

Root manifests already in the repo:
- [`server.json`](../../server.json) — Official MCP Registry manifest (`io.github.jbcallv/shaledb`, backed by `shaledb` PyPI package + `shale mcp` stdio transport)
- [`smithery.yaml`](../../smithery.yaml) — Smithery / stdio directory config

## 1. Publish `python/` to PyPI first
`server.json` points to the `shaledb` PyPI package (`pip install shaledb`, exposing `shale` CLI). Once `python/` is published:

```zsh
cd python
python3 -m pip install --upgrade build twine
python3 -m build
python3 -m twine upload dist/*
```

## 2. Publish to the Official MCP Registry

```zsh
brew install mcp-publisher
mcp-publisher login github
mcp-publisher publish
```

## 3. Submit to Major MCP Directories
1. **Smithery:** Connect `https://github.com/jbcallv/shaledb` on `smithery.ai` (`smithery.yaml` is already at repo root).
2. **Glama / PulseMCP / Awesome-MCP-Servers:** Link `https://github.com/jbcallv/shaledb` and highlight the 5 tools (`shale_query`, `shale_schemas`, `shale_inspect`, `shale_verify`, `shale_connectors`) running offline with `$0` LLM API calls.
