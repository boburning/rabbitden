CREATE TABLE ra_smart_library_shelves (
    shelf_id TEXT NOT NULL PRIMARY KEY CHECK (
        length(shelf_id) = 32
        AND length(CAST(shelf_id AS BLOB)) = 32
        AND shelf_id NOT GLOB '*[^0-9a-f]*'
    ),
    revision TEXT NOT NULL CHECK (
        length(revision) = 32
        AND length(CAST(revision AS BLOB)) = 32
        AND revision NOT GLOB '*[^0-9a-f]*'
    ),
    name TEXT NOT NULL CHECK (
        length(name) BETWEEN 1 AND 120 AND instr(name, char(0)) = 0
    ),
    system_id INTEGER CHECK (system_id BETWEEN 1 AND 4294967295),
    query TEXT CHECK (
        length(query) BETWEEN 1 AND 256 AND instr(query, char(0)) = 0
    )
) STRICT, WITHOUT ROWID;
