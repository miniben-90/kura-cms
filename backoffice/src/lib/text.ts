/** Count followed by the noun, singular for exactly one: `plural(1, "photo")` → "1 photo", `plural(3, "photo")` → "3 photos". */
export function plural(count: number, one: string, many = `${one}s`): string {
  return `${count} ${count === 1 ? one : many}`;
}
