/** first */
/** second */
function twoDocs(): void {}

/**
 * Multi line doc.
 * Second line.
 *
 * @param a ignored tag line
 */
function multi(a: number): void {}

/* plain block, not jsdoc */
function plain(): void {}

// line comment
function line(): void {}

/** empty */
function empty(): void {}

/**
 *
 */
function blank(): void {}

function noDoc(): void {}

/** exported doc */
export function exportedDoc(): void {}

/* plain */
/** jsdoc after plain */
const afterPlain = 1;

/** jsdoc before plain */
/* plain after jsdoc */
function docBeforePlain(): void {}

/** spaced */

function spaced(): void {}
