/** `tags` with every name typed in `text` that is not empty or present yet; commas split a list. */
export function withTags(tags: string[], text: string): string[] {
  const next = [...tags];
  for (const part of text.split(",")) {
    const name = part.trim();
    if (name && !next.includes(name)) next.push(name);
  }
  return next;
}
