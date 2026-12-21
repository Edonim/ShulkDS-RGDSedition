# ShulkDS Short Invite Codes

This is a small Cloudflare Worker that maps short random codes (like `K7Q-M4X`) or optional custom codes (like `CRAFT`) to the full peer-to-peer invite code. No game traffic goes through Cloudflare.

## Features

- Random 6-character codes using easy-to-read letters and numbers.
- Optional custom codes between 4 and 16 characters.
- Duplicate codes are blocked while active.
- Optional single-use mode deletes the code immediately after one friend uses it.
- Active codes expire automatically after 12 hours, or immediately when the host stops sharing.

## Deploy

1. Install Wrangler: `npm install -g wrangler`
2. Sign in: `wrangler login`
3. Deploy from this folder: `wrangler deploy`
4. Copy the `https://shulkds-short-codes.<your-subdomain>.workers.dev` URL that Wrangler prints.

## Configure in ShulkDS

Add your deployed Worker URL to `horizon.txt` inside your ShulkDS game folder:

```text
shortCodeUrl:https://shulkds-short-codes.<your-subdomain>.workers.dev
```

You can also set the `SHULKDS_SHORT_CODE_URL` environment variable on desktop.
