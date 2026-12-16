import type { Me } from './api';

/** Signed-in user + workspace, loaded once by the app layout. */
export const session = $state<{ me: Me | null; quarantined: number }>({ me: null, quarantined: 0 });
