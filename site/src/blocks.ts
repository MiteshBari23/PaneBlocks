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
];

export const gpuiKitVersion = '1.1.0';

/** A site path with the deploy base in front, e.g. /PaneBlocks/shots/x.png on GitHub Pages. */
export const url = (path: string) => import.meta.env.BASE_URL.replace(/\/$/, '') + path;

const sources = import.meta.glob('../../blocks/*/src/*.rs', { query: '?raw', import: 'default', eager: true });
const readmes = import.meta.glob('../../blocks/*/README.md', { eager: true });

/** The file people copy (`src/<name>.rs`) and the example that runs it (`src/main.rs`). */
export function files(slug: string) {
  const name = slug.replaceAll('-', '_');
  return [
    { path: `src/${name}.rs`, code: sources[`../../blocks/${slug}/src/${name}.rs`] as string },
    { path: 'src/main.rs', code: sources[`../../blocks/${slug}/src/main.rs`] as string },
  ];
}

/** The block's README as HTML, without its title. */
export async function readme(slug: string) {
  const md = readmes[`../../blocks/${slug}/README.md`] as { compiledContent: () => Promise<string> | string };
  const html = await md.compiledContent();
  return html
    .replace(/<h1[^>]*>.*?<\/h1>/s, '')
    // shortcut: README links point at files in the repo; send them to the Code tab until the repo is public.
    .replace(/href="(?!https?:|#)[^"]*"/g, 'href="#code"');
}
