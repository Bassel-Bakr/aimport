// Turns the texts for the help of the page into HTML (docs/web.md).

const PAGES = { About: 'about.md', Features: 'features.md' };
const TARGET = `${import.meta.dir}/src/app/core/pages.gen.ts`;

const pages = Object.entries(PAGES).map(async ([name, file]) => {
  const text = await Bun.file(`${import.meta.dir}/../../docs/${file}`).text();
  return { name, html: Bun.markdown.html(text) };
});
const list = JSON.stringify(await Promise.all(pages), null, 2);
const code = `// Written by help.ts.

/** The pages of the help. */
export const PAGES: { name: string; html: string }[] = ${list};
`;
await Bun.write(TARGET, code);
