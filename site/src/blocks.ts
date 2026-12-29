// The blocks shown on the site. Code and docs come from ../blocks/<slug> at build time.
export const blocks = [
  {
    slug: 'settings-window',
    title: 'Settings window',
    summary: 'Custom title bar, collapsible sidebar and four settings pages. Works down to 480 px wide.',
  },
  {
    slug: 'command-palette',
    title: 'Command palette',
    summary: 'Ctrl+K search over files and commands, with shortcut hints and a theme switch.',
  },
  {
    slug: 'file-explorer',
    title: 'File explorer',
    summary: 'Folder tree, list and grid views, search, sorting, rename, delete and a context menu.',
  },
  {
    slug: 'floating-island',
    title: 'Floating island',
    summary: 'A pill at the top of the screen for timers, music, downloads and calls. Click it for controls.',
  },
  {
    slug: 'ai-chat',
    title: 'AI chat',
    summary: 'Streaming Markdown replies, code with Copy, stop, retry and edit, and past chats on the left.',
  },
  {
    slug: 'notification-centre',
    title: 'Notification centre',
    summary: 'A bell with an unread badge and a panel of notifications: read, snooze, dismiss, actions and Do Not Disturb.',
  },
];

export const gpuiKitVersion = '1.1.0';
export const repo = 'https://github.com/MiteshBari23/PaneBlocks';

/** A site path with the deploy base in front, e.g. /PaneBlocks/shots/x.png on GitHub Pages. */
export const url = (path: string) => import.meta.env.BASE_URL.replace(/\/$/, '') + path;

const sources = import.meta.glob('../../blocks/*/src/*.rs', { query: '?raw', import: 'default', eager: true });
const readmes = import.meta.glob('../../blocks/*/README.md', { eager: true });

/** The file people copy (`src/<name>.rs`), the example that runs it (`src/main.rs`) and any demo controls. */
export function files(slug: string) {
  const name = slug.replaceAll('-', '_');
  return [`src/${name}.rs`, 'src/main.rs', 'src/demo.rs']
    .map((path) => ({ path, code: sources[`../../blocks/${slug}/${path}`] as string | undefined }))
    .filter((f): f is { path: string; code: string } => f.code !== undefined);
}

/** The block's README as HTML, without its title. */
export async function readme(slug: string) {
  const md = readmes[`../../blocks/${slug}/README.md`] as { compiledContent: () => Promise<string> | string };
  const html = await md.compiledContent();
  return html
    .replace(/<h1[^>]*>.*?<\/h1>/s, '')
    // README links are relative to the block folder; point them at the file on GitHub.
    .replace(/href="(?!https?:|#)([^"]*)"/g, `href="${repo}/blob/main/blocks/${slug}/$1"`);
}
