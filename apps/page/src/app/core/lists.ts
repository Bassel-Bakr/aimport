// What changes in the list of scenarios.

/** Names a count of scenarios, new ones or all. */
const named = (count: number, kind = ''): string =>
  `${count.toLocaleString('en')} ${kind}${count === 1 ? 'scenario' : 'scenarios'}`;

/** Says how many scenarios are new and how many are gone, from the numbers of those before and now. */
export function difference(old: ReadonlySet<number>, now: ReadonlySet<number>): string {
  const added = [...now].filter((id) => !old.has(id)).length;
  const gone = [...old].filter((id) => !now.has(id)).length;
  if (!added && !gone) return `Nothing has changed. There are ${named(now.size)}.`;
  const parts = [
    ...(added ? [named(added, 'new ')] : []),
    ...(gone ? [`${gone.toLocaleString('en')} ${gone === 1 ? 'is' : 'are'} gone`] : []),
  ];
  return `${parts.join(', ')}.`;
}
