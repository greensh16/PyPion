/* Generate the small PION PDB II fixtures. Run from this directory. */
#include <assert.h>
#include <silo.h>
#include <stdio.h>

static const double pc = 3.085677581491367e18;

static void write_header(DBfile *file, int rank, int levels, int format)
{
    int scalar[] = {1}, axes[] = {3};
    int cycle = 10, processes = 1, dims[] = {2, 3, 2};
    double time = 3.15576e13;
    double domain_min[] = {0, 0, -pc}, domain_max[] = {2 * pc, 3 * pc, pc};

    assert(DBWrite(file, "cycle", &cycle, scalar, 1, DB_INT) == 0);
    assert(DBMkDir(file, "header") == 0);
    assert(DBSetDir(file, "header") == 0);
    assert(DBWrite(file, "gridndim", &rank, scalar, 1, DB_INT) == 0);
    assert(DBWrite(file, "grid_nlevels", &levels, scalar, 1, DB_INT) == 0);
    assert(DBWrite(file, "MPI_nproc", &processes, scalar, 1, DB_INT) == 0);
    assert(DBWrite(file, "NGrid", dims, axes, 1, DB_INT) == 0);
    assert(DBWrite(file, "t_sim", &time, scalar, 1, DB_DOUBLE) == 0);
    assert(DBWrite(file, "Xmin", domain_min, axes, 1, DB_DOUBLE) == 0);
    assert(DBWrite(file, "Xmax", domain_max, axes, 1, DB_DOUBLE) == 0);
    if (format == 2)
        assert(DBWrite(file, "silo_format", &format, scalar, 1, DB_INT) == 0);
    assert(DBSetDir(file, "/") == 0);
}

static void write_level(DBfile *file, int rank, int level, int format)
{
    int axes[] = {3}, ndims[] = {3, 4, 3}, dims[] = {2, 3, 2};
    double x[] = {0, pc, 2 * pc}, y[] = {0, pc, 2 * pc, 3 * pc};
    double z[] = {-pc, 0, pc};
    if (level == 1) {
        for (int i = 0; i < 3; ++i) x[i] = (x[i] + pc) / 2;
        for (int i = 0; i < 4; ++i) y[i] /= 2;
    }
    const void *coords[] = {x, y, z};
    double lo[] = {x[0], y[0], z[0]}, hi[] = {x[2], y[3], z[2]};

    if (format == 2) {
        char directory[32];
        snprintf(directory, sizeof directory, "level_%02d", level);
        assert(DBMkDir(file, directory) == 0);
        assert(DBSetDir(file, directory) == 0);
    } else {
        assert(DBSetDir(file, "header") == 0);
    }
    assert(DBWrite(file, "level_xmin", lo, axes, 1, DB_DOUBLE) == 0);
    assert(DBWrite(file, "level_xmax", hi, axes, 1, DB_DOUBLE) == 0);
    if (format == 1)
        assert(DBSetDir(file, "/") == 0);

    assert(DBPutQuadmesh(file, "mesh", NULL, coords, ndims, rank, DB_DOUBLE,
                        DB_COLLINEAR, NULL) == 0);
    double density[12], temperature[12];
    for (int i = 0; i < 12; ++i) {
        density[i] = (double)(i + 1 + level * 100);
        temperature[i] = 10 * density[i];
    }
    assert(DBPutQuadvar1(file, "Density", "mesh", density, dims, rank, NULL, 0,
                        DB_DOUBLE, DB_ZONECENT, NULL) == 0);
    DBoptlist *options = DBMakeOptlist(1);
    assert(options);
    assert(DBAddOption(options, DBOPT_UNITS, "K") == 0);
    assert(DBPutQuadvar1(file, "Temperature", "mesh", temperature, dims, rank,
                        NULL, 0, DB_DOUBLE, DB_ZONECENT, options) == 0);
    assert(DBFreeOptlist(options) == 0);
    assert(DBSetDir(file, "/") == 0);
}

static void write_snapshot(const char *path, int rank, int first, int levels, int format)
{
    DBfile *file = DBCreate(path, DB_CLOBBER, DB_LOCAL, "PION fixture", DB_PDB);
    assert(file);
    write_header(file, rank, levels, format);
    if (format == 2) {
        for (int level = 0; level < levels; ++level)
            write_level(file, rank, level, format);
    } else {
        write_level(file, rank, first, format);
    }
    assert(DBClose(file) == 0);
}

int main(void)
{
    write_snapshot("pion-1d.silo", 1, 0, 1, 1);
    write_snapshot("pion-2d-level00.silo", 2, 0, 2, 1);
    write_snapshot("pion-2d-level01.silo", 2, 1, 2, 1);
    write_snapshot("pion-3d.silo", 3, 0, 1, 1);
    write_snapshot("pion-format2-2d.silo", 2, 0, 2, 2);
    write_snapshot("pion-format2-3d.silo", 3, 0, 2, 2);
    return 0;
}
