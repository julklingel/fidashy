/** Marks the logo in the app where the one of the opening animation lands. */
export const SPLASH_TARGET = 'data-splash-target';

/** Shows the app after this time, even if it is not ready. */
const LONGEST_WAIT = 3000;

/** For windows that open without the animation. */
export const skipSplash = () => document.getElementById('splash')?.remove();

/**
 * Ends the opening animation of `app.html`: waits until the logo is drawn and the app is ready,
 * then moves the logo to its place in the app while the app fades in.
 */
export async function endSplash(ready: Promise<unknown>) {
	const splash = document.getElementById('splash');
	const backdrop = document.getElementById('splash-backdrop');
	const logo = document.getElementById('splash-logo');
	if (!splash || !backdrop || !logo) return;

	const drawn = splash.getAnimations({ subtree: true }).map((animation) => animation.finished);
	const timeout = new Promise((done) => setTimeout(done, LONGEST_WAIT));
	await Promise.allSettled([...drawn, Promise.race([ready, timeout])]);

	splash.style.pointerEvents = 'none';
	const target = document.querySelector<SVGElement>(`[${SPLASH_TARGET}]`);
	const to = target?.getBoundingClientRect();
	const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

	// The sidebar can be closed, and then there is no place to move to.
	if (!target || !to || to.width === 0 || to.right <= 0 || still) {
		await fadeOut(splash, 200);
		splash.remove();
		return;
	}

	const from = logo.getBoundingClientRect();
	const move = `translate(${to.x - from.x}px, ${to.y - from.y}px) scale(${to.width / from.width})`;
	target.style.visibility = 'hidden';
	const landing = logo.animate(
		{ transform: ['none', move] },
		{ duration: 480, easing: 'cubic-bezier(0.65, 0, 0.15, 1)', fill: 'forwards' }
	);
	await Promise.allSettled([landing.finished, fadeOut(backdrop, 380)]);
	target.style.visibility = '';
	splash.remove();
}

function fadeOut(element: HTMLElement, duration: number) {
	return element.animate({ opacity: [1, 0] }, { duration, easing: 'ease-out', fill: 'forwards' })
		.finished;
}
