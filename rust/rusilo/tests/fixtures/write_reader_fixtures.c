/* Generate the companion PDB II and native HDF5 fixtures with LLNL Silo.
   Run the executable from this directory. */
#include <assert.h>
#include <silo.h>

static void write_mesh(DBfile *file, const float *x)
{
    const float y[] = {10, 20, 40};
    const void *coords[] = {x, y};
    const int dims[] = {3, 3};
    assert(DBPutQuadmesh(file, "grid", NULL, coords, dims, 2, DB_FLOAT,
                        DB_COLLINEAR, NULL) == 0);
}

static void write_companion_files(void)
{
    const int variable_types[] = {DB_QUADVAR, DB_QUADVAR};
    const int mesh_types[] = {DB_QUAD_RECT, DB_QUAD_RECT};
    const int dims[] = {2, 2};
    const char *variables[] = {
        "./external-blocks.silo:/left/zone", "external-blocks.silo:/right/zone"
    };
    const char *meshes[] = {"left/grid", "external-master.silo:/right/grid"};
    DBoptlist *options = DBMakeOptlist(1);
    assert(options);
    assert(DBAddOption(options, DBOPT_MMESH_NAME, "external-blocks.silo:/Mesh") == 0);
    DBfile *master = DBCreate("external-master.silo", DB_CLOBBER, DB_LOCAL, NULL, DB_PDB);
    assert(master);
    assert(DBPutMultivar(master, "Temperature", 2, variables, variable_types, options) == 0);
    assert(DBFreeOptlist(options) == 0);
    assert(DBMkDir(master, "right") == 0);
    assert(DBSetDir(master, "right") == 0);
    const float descending[] = {6, 4, 3};
    write_mesh(master, descending);
    assert(DBClose(master) == 0);

    DBfile *blocks = DBCreate("external-blocks.silo", DB_CLOBBER, DB_LOCAL, NULL, DB_PDB);
    assert(blocks);
    assert(DBPutMultimesh(blocks, "Mesh", 2, meshes, mesh_types, NULL) == 0);
    assert(DBMkDir(blocks, "left") == 0);
    assert(DBSetDir(blocks, "left") == 0);
    const float ascending[] = {0, 1, 3};
    write_mesh(blocks, ascending);
    const float left[] = {11, 12, 21, 22};
    assert(DBPutQuadvar1(blocks, "zone", "grid", left, dims, 2, NULL, 0, DB_FLOAT,
                        DB_ZONECENT, NULL) == 0);
    const short tags[] = {-7, 3, 1024, 0};
    assert(DBPutQuadvar1(blocks, "tags", "grid", tags, dims, 2, NULL, 0, DB_SHORT,
                        DB_ZONECENT, NULL) == 0);
    const float second[] = {-11, -12, -21, -22};
    const char *component_names[] = {"u", "v"};
    const void *components[] = {left, second};
    assert(DBPutQuadvar(blocks, "velocity", "grid", 2, component_names, components,
                        dims, 2, NULL, 0, DB_FLOAT, DB_ZONECENT, NULL) == 0);
    assert(DBSetDir(blocks, "/") == 0);
    assert(DBMkDir(blocks, "right") == 0);
    assert(DBSetDir(blocks, "right") == 0);
    const float right[] = {14, 13, 24, 23};
    assert(DBPutQuadvar1(blocks, "zone", "external-master.silo:/right/grid", right,
                        dims, 2, NULL, 0, DB_FLOAT, DB_ZONECENT, NULL) == 0);
    assert(DBClose(blocks) == 0);
}

static void write_hdf5(void)
{
    DBfile *file = DBCreate("native-hdf5.silo", DB_CLOBBER, DB_LOCAL, NULL, DB_HDF5);
    assert(file);
    const float x[] = {10, 20, 40, 80};
    const float y[] = {100, 110, 120};
    const void *coords[] = {x, y};
    const int node_dims[] = {4, 3};
    const int zone_dims[] = {3, 2};
    assert(DBPutQuadmesh(file, "grid", NULL, coords, node_dims, 2, DB_FLOAT,
                        DB_COLLINEAR, NULL) == 0);
    int major_order = DB_COLMAJOR;
    DBoptlist *options = DBMakeOptlist(2);
    assert(options);
    assert(DBAddOption(options, DBOPT_MAJORORDER, &major_order) == 0);
    assert(DBAddOption(options, DBOPT_UNITS, "K") == 0);
    const float temperature[] = {1, 4, 2, 5, 3, 6};
    assert(DBPutQuadvar1(file, "temperature", "grid", temperature, zone_dims, 2,
                        NULL, 0, DB_FLOAT, DB_ZONECENT, options) == 0);
    assert(DBFreeOptlist(options) == 0);
    assert(DBClose(file) == 0);
}

int main(void)
{
    write_companion_files();
    write_hdf5();
    return 0;
}
