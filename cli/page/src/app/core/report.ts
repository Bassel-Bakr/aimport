// Reads the report of a conversion.

/** Something in the report. */
export interface Remark {
  /** What it is about. */
  text: string;
  /** Why. */
  reasons: string[];
}

/** A part of the report. */
export interface Part {
  /** What became of everything in it. */
  name: 'Not converted' | 'Approximated' | 'Converted';
  /** What is in it. */
  remarks: Remark[];
}

const NAMES: Part['name'][] = ['Not converted', 'Approximated', 'Converted'];

/** Splits a report into its parts, with what is lost first. */
export function read(report: string): Part[] {
  const parts = new Map<string, Remark[]>();
  let part: Remark[] = [];
  for (const line of report.split('\n')) {
    if (/^\S.*:$/.test(line)) parts.set(line.slice(0, -1), (part = []));
    else if (/^ {2}\S/.test(line)) part.push({ text: line.trim(), reasons: [] });
    else if (/^ {3,}\S/.test(line)) part[part.length - 1]?.reasons.push(line.trim());
  }
  return NAMES.flatMap((name) => {
    const remarks = parts.get(name);
    return remarks ? [{ name, remarks }] : [];
  });
}
