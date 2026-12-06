-- A scan names only a recorded Grype DB (Story 2.4 review): `feeds` records a version before it activates its folder.
ALTER TABLE scan.scans
    ADD CONSTRAINT scans_db_version_fkey FOREIGN KEY (db_version) REFERENCES feeds.grype_databases (version);
