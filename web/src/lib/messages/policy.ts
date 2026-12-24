// The message catalogue, Settings → Policy part (UX-DR33): the signature policy panel (Story 4.10, D3).

export const policy = {
	title: 'Signature policy',
	summary:
		'Armoury checks the signatures of registry images and OCI artifacts against these signers. A result is shown on each piece of software; it is never a finding.',
	empty: 'No trusted signers. Armoury checks no signatures until you add one.',
	helm: 'Set in Helm values (control-plane.signatures.trustedSigners). Change it there.',
	readOnly: 'An admin adds and removes trusted signers.',
	signersLabel: 'Trusted signers',
	keyKind: 'Public key',
	keylessKind: 'Keyless signer',
	keyLine: (fingerprint: string): string => fingerprint,
	keylessLine: (subject: string, issuer: string): string => `${subject} (${issuer})`,
	version: (version: number, when?: string, who?: string): string =>
		`Version ${version}${when ? ` · ${when}` : ''}${who ? ` · ${who}` : ''}`,
	remove: 'Remove',
	removeLabel: (what: string): string => `Remove ${what}`,
	addKey: 'Add a public key',
	keyField: 'Public key (PEM)',
	addKeyless: 'Add a keyless signer',
	issuerField: 'OIDC issuer',
	subjectField: 'Subject',
	add: 'Add',
	saving: 'Saving…'
} as const;
