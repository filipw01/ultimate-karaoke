/**
 * Runs `work` once at a time. Calls that come meanwhile become one more run with the newest state: typing fast asks for
 * the last word, not for every letter, and an old answer never replaces a newer one.
 */
export function latestOnly(work: () => Promise<void>, failed: (error: unknown) => void): () => Promise<void> {
  let running: Promise<void> | undefined;
  let again = false;
  const run = async () => {
    do {
      again = false;
      try {
        await work();
      } catch (error) {
        failed(error);
      }
    } while (again);
    running = undefined;
  };
  return () => {
    again = true;
    return (running ??= run());
  };
}
