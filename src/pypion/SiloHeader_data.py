# Author: Sam Green, Created: 18-10-17
# Script opens up the header of silo files and saves some variables.

# New comments:
# - 2016-12.14 JM: ReadData has a CLOSE() function that calls the OpenSilo
#   CLOSE() function.  Xmin/Xmax/time etc. all now new directory to /header.
# - 15-02-2019 SG: Added new functions level_max and level_min and nlevels to help with nested grid python.
# - 22-04-2020 SG: Added all functions that use the init function in the OpenData class.
# - 22-04-2020 SG: Removed hard-coded cm in xmax and xmin.
# - 2026-12-03 JM: Snapshots with all levels in one set of files (PION
#   silo_format 2, since 3.0.0-dev.2): one file name (the _0000 file) gives
#   all levels, in /level_LL.  Old snapshots (one file per level) are
#   read as before, from a list of files.

import sys
from os import PathLike, fsdecode
from os import path as ospath
from pathlib import Path
from types import SimpleNamespace

import numpy as np
from astropy import units as u


class OpenData:
    def __init__(self, files, *, backend="silo"):
        """Open one snapshot with C Silo or the opt-in Rusilo PDB II reader."""
        if backend not in ("silo", "rusilo"):
            raise ValueError(f"Unknown backend {backend!r}; choose 'silo' or 'rusilo'")
        if isinstance(files, (str, bytes, PathLike)):
            files = [files]
        self.data = [fsdecode(file) for file in files]
        if not self.data:
            raise ValueError("A snapshot needs at least one primary Silo file")

        self._backend = backend
        if backend == "rusilo":
            try:
                from .rusilo import SiloFile
            except ImportError as error:
                raise ImportError(
                    "The bundled Rusilo extension could not be imported. Install a PyPion "
                    "wheel or build PyPion from source."
                ) from error
            self._open_file = SiloFile
        else:
            silo_lib = str(Path.home() / ".local" / "silo" / "lib")
            if silo_lib not in sys.path:
                sys.path.insert(0, silo_lib)
            import Silo

            self._open_file = Silo.Open

        self.OpenFile = self.data[0]
        self.db = self._open_file(self.OpenFile)
        self._entries = {}
        self.level = 0
        if backend == "rusilo":
            try:
                self.format = int(self._read_var("/header", "silo_format"))
            except KeyError:
                self.format = 1
        else:
            self.db.SetDir("/header")
            self.format = (
                int(self.db.GetVar("silo_format"))
                if "silo_format" in self.db.GetToc().var_names
                else 1
            )

    def _read_var(self, directory, name):
        if self._backend == "silo":
            self.db.SetDir(directory)
            return self.db.GetVar(name)
        if self.db is None:
            raise ValueError("Silo data is closed")
        path = f"{directory.rstrip('/')}/{name}"
        if self._rusilo_entries().get(path.lstrip("/")) == "char":
            # Like C Silo: a tuple of the ';'-separated parts (one for a
            # plain string), or the string itself if it has none.
            text = self.db.read_string(path)
            parts = tuple(part for part in text.split(";") if part)
            return parts if parts else text
        values = self.db.read_numeric(path)
        return values[0] if len(values) == 1 else tuple(values)

    def _rusilo_entries(self):
        """PDB symbols of the open Rusilo file and their types (cached)."""
        if self.OpenFile not in self._entries:
            self._entries[self.OpenFile] = self.db.list_entries()
        return self._entries[self.OpenFile]

    def _require_c_silo(self, method):
        if self._backend != "silo":
            raise NotImplementedError(f"{method} requires backend='silo'")

    # Directory with the data of the current level ("/" for old files).
    def level_dir(self):
        if self.format >= 2:
            return "/level_%02d" % self.level
        return "/"

    # Call this function with a for loop to cycle through each level:
    # selects the level's directory (new layout) or opens the level's file
    # (old layout).
    def open(self, level):
        if self._backend == "rusilo":
            if level < 0:
                raise IndexError(f"No PION level {level}")
            filename = self.data[0 if self.format >= 2 else level]
            reader = self.db if filename == self.OpenFile else self._open_file(filename)
            if self.format >= 2:
                num_levels, = reader.read_numeric("/header/grid_nlevels")
                if level >= num_levels:
                    raise IndexError(f"No PION level {level}")
            self.db = reader
            self.OpenFile = filename
            self.level = level
            return

        self.level = level
        if self.format >= 2:
            if self.OpenFile != self.data[0]:
                self.db.Close()
                self.db = self._open_file(self.data[0])
                self.OpenFile = self.data[0]
            self.db.SetDir('/header')
            return
        self.db.Close()
        self.db = self._open_file(self.data[level])
        self.db.SetDir('/header')
        self.OpenFile = self.data[level]

    # To close all the variables after use.
    def close(self):
        if self._backend == "silo":
            self.db.Close()
        else:
            self.db = None
        self.OpenFile = ""

    # Returns the header information:
    # With backend='rusilo': the names of the plain variables and the
    # subdirectories of /header (var_names, dir_names, nvar, ndir).
    def header_info(self):
        if self._backend == "silo":
            return self.db.GetToc()
        if self.db is None:
            raise ValueError("Silo data is closed")
        var_names, dir_names = [], []
        for name, kind in self._rusilo_entries().items():
            if not name.startswith("header/"):
                continue
            rest = name[len("header/"):]
            if kind == "Directory":
                rest = rest.rstrip("/")
                if rest and "/" not in rest:
                    dir_names.append(rest)
            elif rest and "/" not in rest and not kind.endswith("*"):
                var_names.append(rest)
        return SimpleNamespace(var_names=tuple(sorted(var_names)),
                               dir_names=tuple(sorted(dir_names)),
                               nvar=len(var_names),
                               ndir=len(dir_names))

    # Xmax variable contains the max value for each axis of the grid, for each level
    def xmax_all(self):
        l = self.nlevels()
        xmax = [[None]] * l
        for i in range(l):
            self.open(i)
            xmax[i] = self.level_max()
        return xmax

    # Xmin variable contains the min value for every axis of the grid.
    def xmin_all(self):
        l = self.nlevels()
        xmin = [[None]] * l
        for i in range(l):
            self.open(i)
            xmin[i] = self.level_min()
        return xmin

    # Xmax variable contains the max value for every axis of the grid.
    def xmax(self):
        return self._read_var("/header", "Xmax")

    # Xmin variable contains the min value for every axis of the grid.
    def xmin(self):
        return self._read_var("/header", "Xmin")

    # level_xmax variable contains the max value for every axes of each level.
    def level_max(self):
        directory = self.level_dir() if self.format >= 2 else "/header"
        return self._read_var(directory, "level_xmax")

    # level_xmin variable contains the min value for every axis of each level.
    def level_min(self):
        directory = self.level_dir() if self.format >= 2 else "/header"
        return self._read_var(directory, "level_xmin")

    # nlevels variable contains the number of levels in the simulation.
    def nlevels(self):
        return self._read_var("/header", "grid_nlevels")

    # Number of levels to read: all levels of a snapshot in one set of
    # files, or the number of level files given (old layout).
    def nlevels_to_read(self):
        if self.format >= 2:
            return int(self.nlevels())
        return min(int(self.nlevels()), len(self.data))

    # ndim variable: how many spatial dimensions on grid
    def ndim(self):
        return self._read_var("/header", "gridndim")

    # cycle is the simulation timestep on the finest level.
    def cycle(self):
        return self._read_var("/", "cycle")

    # sim_time variable contains the simulation time.
    def sim_time(self):
        return self._read_var("/header", "t_sim") * u.second

    # ngrid variable contains the size of the grid.
    def ngrid(self):
        return [int(size) for size in self._read_var("/header", "NGrid")]

    # nproc variable contains the number of domains in the silo file.
    def nproc(self):
        return self._read_var("/header", "MPI_nproc")

    # dom_size contains the size of the domain in the grid.
    def dom_size(self):
        ndom = np.array([1, 1, 1])
        cells = np.copy(self.ngrid())
        i = 1
        while i < self.nproc():
            axis = np.argmax(cells)
            i *= 2
            ndom[axis] *= 2
            cells[axis] /= 2
        domsize = self.ngrid() / ndom
        domsize = [int(_) for _ in domsize]
        ndom1 = ndom
        ndom1 = [int(_) for _ in ndom1]
        return {'DomSize': domsize, 'Ndom': ndom1}

    # Retrieves the requested data from the silo file
    def variable(self, par):
        self._require_c_silo("variable")
        # Saves the selected data as a variable.
        param = self.db.GetVar(par + "_data")
        # Saves the selected data's dimensions.
        param_dims = self.db.GetVar(par + "_dims")
        # Reshapes the dimensions into the correct orientation.
        if (self.ndim() == 1):
            param_dims = [param_dims]
        else:
            param_dims = param_dims[::-1]
        # Puts the array into the correct format, i.e. (a,b).
        param = np.array(param).reshape(param_dims)
        # return the data, and the number of dimensions
        return param, len(param_dims)

    # Opens up the sub-domains and saves the data specified in "variable".
    # "data" is a string corresponding to a scalar variable, e.g. "Density"
    def parameter(self, data):
        self._require_c_silo("parameter")
        array_param = []  # data for each sub-domain
        exten_param = []  # min-extents of each sub-domain
        # the level's multimesh: in /level_LL (new layout) or / (old)
        self.db.SetDir(self.level_dir())
        extents = self.db.GetVar("MultiMesh_extents")
        i = 0  # index in extents
        pp = self.db.GetVar(data + "_varnames")
        newfile = ""
        nowfile = self.OpenFile
        newpar = ""
        origfile = ""
        #for n in paths:
        for n in pp:
            if n == "":
                continue  # 1st and last elements are empty
            # if "n" contains a ":" then the domain is in a different file.
            # We need to close the current file and open another one.
            loc = n.find(":")
            if loc != -1:
                if (newfile == ""):
                    origfile = self.OpenFile
                    nowfile = self.OpenFile
                else:
                    nowfile = newfile
                # split newfile into filename + location
                newfile = n[:loc]
                newpar = n[loc + 1:]
                # append full path to new filename
                newfile = ospath.join(ospath.dirname(self.OpenFile), newfile)
                # only close old / open new file if they are not the same file
                if (newfile != nowfile):
                    self.db.Close()
                    self.db = self._open_file(newfile)
                    self.db.SetDir("/")
                    nowfile = newfile
            elif nowfile != self.OpenFile:
                # domain in the first file, but another file is open
                self.db.Close()
                self.db = self._open_file(self.OpenFile)
                newpar = n
                nowfile = self.OpenFile
                newfile = ""
            else:
                # nothing do do because domain is in my file.
                newpar = n
                nowfile = self.OpenFile
            #print(nowfile,newpar)
            d, v = ospath.split(newpar)
            rank = d[6:10]  # save rank so i can get extents.
            self.db.SetDir(d)
            variable_data, idim = self.variable(v)
            array_param.append(variable_data)
            min_extents = extents[i:i + idim]
            i = i + 2 * idim
            exten_param.append(min_extents)
        # re-open original file that was being used for the 1st sub-domain.
        self.db.Close()
        self.db = self._open_file(self.OpenFile)
        self.db.SetDir("/")
        return np.array(array_param), np.array(exten_param)
