// This utility is deprecated as of round 6: usernames are now entered directly on the
// signup form instead of being parsed out of a LinkedIn URL. The function is kept as a
// no-op exported shim so imports from older branches continue to compile, but it's no
// longer referenced anywhere and can be deleted in a follow-up commit.

export function parseLinkedinId(input: string): string {
  return input.trim();
}
