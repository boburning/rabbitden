import { readFile } from 'node:fs/promises';

export async function hasDirectChildListener(
  listenerPids: string[],
  driverPid: number,
  readStatus = (pid: string) => readFile(`/proc/${pid}/status`, 'utf8'),
): Promise<boolean> {
  for (const pid of listenerPids) {
    let status: string;
    try {
      status = await readStatus(pid);
    } catch (error) {
      // procfs can lose the task during lookup or after the status file is opened.
      if (
        error instanceof Error &&
        'code' in error &&
        (error.code === 'ENOENT' || error.code === 'ESRCH')
      )
        continue;
      throw error;
    }
    const identity = [...status.matchAll(/^(Pid|PPid):([^\n]*)/gm)];
    if (
      identity.length === 2 &&
      identity.some(([, field, value]) => field === 'Pid' && value?.trim() === pid) &&
      identity.some(([, field, value]) => field === 'PPid' && value?.trim() === String(driverPid))
    )
      return true;
  }
  return false;
}
