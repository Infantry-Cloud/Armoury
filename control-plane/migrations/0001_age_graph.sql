-- The AGE graph `armoury` (blast radius and exposure queries in later stories).
-- NOTE: create_graph needs ag_catalog on the search_path; SET LOCAL ends with this migration's transaction.
SET LOCAL search_path = ag_catalog, public;
SELECT create_graph('armoury');
