# Author: Sam Green, Created: 20-10-17
# Script that defines functions to use the data created from core2D_Silo.py to plot the silo file's data.

# Comments from previous script version (Silo_Plot.py):
# -2016-09-22 SG: Created to work with the Bubble Nebula simulations, adapted from MultiMesh_Silo_plot.py.
# -2016-09-23 JM/SG: Correction to fix the "too many files open" bug; edited to accommodate new InputValues class.
# -2016-12-14 JM: Set up instance of class "ThisFile" to try to fix
#   memory leak problems.  Also only setup InputValues() once.
# -2017-01-17 SG: Set density and temperature to a constant max and min.
# -2017-5-22 SG: Few small changes made to fix some bugs.

# New comments:
# -2017-10-28 SG: Set up plotting code as a function
# -2017-11-6 SG: New class to plot velocity data as vector/streamline
# -2017-12-05 SG: Few changes made to temp plotting function.
# -2019-07-22 SG: Added class to plot slices of the 3D data.
# -2019-08-12 SG: Tidied up a few things.

#############################################################
# Here's what each function does at a glance:

# 3D stuff:
# XZslice - plots a slice in the XZ-direction.
# XYslice - plots a slice in the XY-direction.
# XZXYslice - plots a slice in the XZ and XY -direction onto the same figure.

# magplot - plots the magnitude of the magnetic field.
#----------------------------------------------------------
# 2D stuff:
# plot_single - plots a single parameter in the top-half of the sim.
# plot_double - plots 1 parameter above the x-axis and another below it.
# Used when you've anly simulated half on the 2D object.

#############################################################
# -------------- Set of libraries needed:
from .ReadData import ReadData

import matplotlib
# Using this to stop matplotlib from using a $DISPLAY environment variable.
# i.e. This now works over ssh.
#matplotlib.use('Agg')
from matplotlib.colorbar import Colorbar
import matplotlib.pyplot as plt
import matplotlib as mpl
from mpl_toolkits.axes_grid1 import make_axes_locatable
import matplotlib.gridspec as gridspec

import numpy as np
from astropy import units as u

plt.rc('font', **{'size': 12})
# plt.rc('lines', linewidth=2)
plt.rc('font', weight='bold')  # <-------------

# -------------- Class to plot the data from 2d Silo files.


class Plotting2d(ReadData):

    def plotsilo_2d(self, lim_min, lim_max, fig, var1, var2):
        time = self.sim_time().to_value(u.Myr)
        for panel, settings in enumerate((var1, var2), start=1):
            ax = fig.add_subplot(2, 1, panel)
            reflected = panel == 2
            field, vmax, vmin, cmap, scale = settings[:5]
            snapshot = self.get_2Darray(field)
            lower = (np.asarray(snapshot["min_extents"]) * u.cm).to_value(u.pc)
            upper = (np.asarray(snapshot["max_extents"]) * u.cm).to_value(u.pc)
            for data, lo, hi in zip(snapshot["data"], lower, upper):
                image_data = np.log10(data) if scale == "log" else data
                if reflected:
                    image_data = image_data[::-1, :]
                    y_min, y_max = -hi[1], -lo[1]
                else:
                    y_min, y_max = lo[1], hi[1]
                image = ax.imshow(image_data,
                                  interpolation="nearest",
                                  cmap=cmap,
                                  extent=[lo[0], hi[0], y_min, y_max],
                                  origin="lower",
                                  vmax=vmax,
                                  vmin=vmin)
            ax.set_xlim(lim_min[0].value, lim_max[0].value)
            if reflected:
                ax.set_ylim(-lim_max[1].value, -lim_min[1].value)
                ax.set_xlabel("x-axis (pc)")
                ax.set_ylabel("y-axis (pc)")
            else:
                ax.set_title(f"Time = {time:.5f} Myr")
                ax.set_ylim(lim_min[1].value, lim_max[1].value)
                ax.xaxis.set_visible(False)
            colorbar = make_axes_locatable(ax).append_axes(
                "right", size="5%", pad=0.05)
            label = f"log10({field})" if scale == "log" else field
            fig.colorbar(image, cax=colorbar, label=label)
        fig.subplots_adjust(wspace=0, hspace=0)
        return fig

    def plot2d_1(self, param, Fig, var1):

        # assign necessary data to arrays.
        data = self.get_2Darray(param)['data']

        lim_max = (self.get_2Darray(param)['max_extents'] * u.cm).to(u.pc)
        lim_min = (self.get_2Darray(param)['min_extents'] * u.cm).to(u.pc)
        # sim_time = self.get_2Darray(param)['sim_time'].to(u.Myr)

        fig = Fig
        ax1 = fig.add_subplot(1, 1, 1)
        ax1.set_xlim(lim_min[0][0].value, lim_max[0][0].value)
        ax1.set_ylim(lim_min[0][1].value, lim_max[0][1].value)
        ax1.set_xlabel('x-axis (pc)')
        ax1.set_ylabel('y-axis (pc)')

        for i in range(len(data)):
            x = data[i]
            log_data = np.log10(x)

            # --------------Left Plot----------------------------
            # ax1.set_title('     Time = %5.5f Myr' % sim_time.value)
            im1 = ax1.imshow(log_data,
                             interpolation='nearest',
                             cmap="viridis",
                             extent=[
                                 lim_min[i][0].value, lim_max[i][0].value,
                                 lim_min[i][1].value, lim_max[i][1].value
                             ],
                             origin='lower',
                             vmax=-22,
                             vmin=-27)

        #cbax = plt.subplot(gs[-1, 0:])
        #cb = Colorbar(ax=cbax, mappable=im1, orientation='horizontal', ticklocation='bottom')
        return fig


class Plotting3d(ReadData):

    def plot_slices(self, param, *, y=0.0, z=0.0, cmap="viridis", log=False, limits=None):
        """Plot refined XZ and XY planes at physical coordinates in cm."""
        time = self.sim_time().to_value(u.Myr)
        xz = self.read_refined_slice(param, axis="y", coordinate=y)
        xy = self.read_refined_slice(param, axis="z", coordinate=z)
        from .refinement import _plot_orthogonal_slices

        return _plot_orthogonal_slices(
            xz, xy, time, cmap=cmap, log=log, limits=limits
        )

    def XZXYslice(self, param, Fig, var1):

        # assign necessary data to arrays.
        snapshot = self.get_3Darray(param)
        data = snapshot['data']
        lim_max = (snapshot['max_extents'] * u.cm).to(u.pc)
        lim_min = (snapshot['min_extents'] * u.cm).to(u.pc)
        sim_time = (snapshot['sim_time'] * u.s).to(u.Myr)

        fig = Fig
        gs = gridspec.GridSpec(2,
                               2,
                               height_ratios=[1, 0.05],
                               width_ratios=[1, 1])
        gs.update(left=0.05,
                  right=0.95,
                  bottom=0.08,
                  top=0.93,
                  wspace=0.02,
                  hspace=0.03)

        var = var1

        ax1 = fig.add_subplot(gs[0, 0])
        ax1.set_title(
            '                                                 Time = %5.5f Myr'
            % sim_time.value)
        ax1.set_xlim(lim_min[0][0].value, lim_max[0][0].value)
        ax1.set_ylim(lim_min[0][2].value, lim_max[0][2].value)
        ax1.set_xlabel('x-axis (pc)')
        ax1.set_ylabel('z-axis (pc)')
        ax2 = fig.add_subplot(gs[0, 1])
        # ax2.set_title('Time = %5.5f Myr' % self.sim_time().value)
        ax2.set_xlim(lim_min[0][0].value, lim_max[0][0].value)
        ax2.set_ylim(lim_min[0][1].value, lim_max[0][1].value)
        ax2.set_xlabel('x-axis (pc)')
        ax2.yaxis.set_label_position("right")
        ax2.yaxis.tick_right()
        ax2.set_ylabel('y-axis (pc)')

        for i in range(len(data)):
            x_slice = data[i][var[5], :, :]
            y_slice = data[i][:, var[5], :]

            log_dx = np.log10(x_slice)
            log_dy = np.log10(y_slice)

            # --------------Left Plot----------------------------
            im1 = ax1.imshow(log_dy,
                             interpolation='nearest',
                             cmap="viridis",
                             extent=[
                                 lim_min[i][0].value, lim_max[i][0].value,
                                 lim_min[i][2].value, lim_max[i][2].value
                             ],
                             origin='lower',
                             vmax=-22,
                             vmin=-27)
            # txt1 = ax1.text(0.8, 0.92, r'$log(\rho)$', transform=ax1.transAxes)
            # --------------Right Plot----------------------------
            im2 = ax2.imshow(log_dx,
                             interpolation='nearest',
                             cmap=var[3],
                             extent=[
                                 lim_min[i][0].value, lim_max[i][0].value,
                                 lim_min[i][1].value, lim_max[i][1].value
                             ],
                             origin='lower',
                             vmax=var[1],
                             vmin=var[2])
            # txt2 = ax2.text(0.8, 0.92, r'$log(\rho)$', transform=ax1.transAxes)

            cbax = plt.subplot(gs[-1, 0:])
            cb = Colorbar(ax=cbax,
                          mappable=im1,
                          orientation='horizontal',
                          ticklocation='bottom')
            # cb.set_label(r'Colorbar !', labelpad=10)
        #plt.savefig("test.png", bbox_inches='tight', dpi=300)
        return fig
