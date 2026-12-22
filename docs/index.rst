.. _landing_page:

:layout: landing

Quantum Resource Management Interface (QRMI)
============================================

.. rst-class:: lead

    A thin and vendor agnostic layer to access, control and monitor underlying on-prem or cloud quantum computers.

.. container:: buttons

    :doc:`Docs <getting_started/INSTALLATION>`
    `GitHub <https://github.com/qiskit-community/qrmi>`_

.. rubric:: Supported Vendors
   :class: centered

.. grid:: 1 2 3 6

    .. grid-item::

        .. figure:: /_static/images/ibm-quantum-logo-light.png
           :figclass: light-only
           :width: 90%
           :target: https://www.ibm.com/quantum
           :align: center

    .. grid-item::

        .. figure:: /_static/images/pasqal-logo-light.png
           :figclass: light-only
           :width: 70%
           :target: https://www.pasqal.com/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/alice-and-bob-logo-light.png
           :figclass: light-only
           :width: 100%
           :target: https://alice-bob.com/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/iqm-logo-light.png
           :figclass: light-only
           :width: 50%
           :target: https://iqm.tech/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/oqtopus-logo-light.png
           :figclass: light-only
           :width: 100%
           :target: https://oqtopus-team.github.io/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/qoro-quantum-logo-light.png
           :figclass: light-only
           :width: 70%
           :target: https://qoroquantum.net/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/ibm-quantum-logo-dark.png
           :figclass: dark-only
           :width: 90%
           :target: https://www.ibm.com/quantum
           :align: center

    .. grid-item::

        .. figure:: /_static/images/pasqal-logo-dark.png
           :figclass: dark-only
           :width: 70%
           :target: https://www.pasqal.com/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/alice-and-bob-logo-dark.png
           :figclass: dark-only
           :width: 100%
           :target: https://alice-bob.com/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/iqm-logo-dark.png
           :figclass: dark-only
           :width: 50%
           :target: https://iqm.tech/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/oqtopus-logo-dark.png
           :figclass: dark-only
           :width: 100%
           :target: https://oqtopus-team.github.io/
           :align: center

    .. grid-item::

        .. figure:: /_static/images/qoro-quantum-logo-dark.png
           :figclass: dark-only
           :width: 70%
           :target: https://qoroquantum.net/
           :align: center

.. raw:: html

   <div style="text-align:center">

|License| |Current Release| |Platform| \ 
 |PyPI - Python Version| |manylinux| |C99| |Lua| |Minimum rustc 1.91| \ 
 |Downloads| |Download2| |DOI| |arXiv| |CI|

.. raw:: html

   </div>

.. |License| image:: https://img.shields.io/github/license/qiskit-community/qrmi.svg?
   :target: https://opensource.org/licenses/Apache-2.0
.. |Current Release| image:: https://img.shields.io/github/release/qiskit-community/qrmi.svg?
   :target: https://github.com/qiskit-community/qrmi/releases
.. |Platform| image:: https://img.shields.io/badge/%F0%9F%92%BB_Platform-Linux%20%7C%20macOS-blue
.. |PyPI - Python Version| image:: https://img.shields.io/pypi/pyversions/qrmi
.. |manylinux| image:: https://img.shields.io/badge/manylinux-2__28-blue.svg?logo=linux&logoColor=white
.. |C99| image:: https://img.shields.io/badge/C-C99-blue.svg?logo=c&logoColor=white
.. |Lua| image:: https://img.shields.io/badge/lua-5.2%2B-blue.svg?logo=lua&logoColor=white
.. |Minimum rustc 1.91| image:: https://img.shields.io/badge/rustc-1.91+-blue.svg
   :target: https://rust-lang.github.io/rfcs/2495-min-rust-version.html
.. |Downloads| image:: https://img.shields.io/pypi/dm/qrmi.svg
   :target: https://pypi.org/project/qrmi/
.. |Download2| image:: https://static.pepy.tech/badge/qrmi
   :target: https://pepy.tech/project/qrmi
.. |DOI| image:: https://zenodo.org/badge/DOI/10.5281/zenodo.20650771.svg
   :target: https://doi.org/10.5281/zenodo.20650771
.. |arXiv| image:: https://img.shields.io/badge/arXiv-2506.10052-b31b1b.svg
   :target: https://arxiv.org/abs/2506.10052
.. |CI| image:: https://github.com/qiskit-community/qrmi/actions/workflows/on-schedule.yml/badge.svg
   :target: https://github.com/qiskit-community/qrmi/actions/workflows/on-schedule.yml

The :ref:`Quantum Resource Management Interface <qrmi_overview>` (QRMI) is a vendor-agnostic
library for high-performance compute (HPC) systems to access, control,
and monitor the behavior of quantum computational resources. It acts as
a thin middleware layer that abstracts away the complexities associated
with controlling quantum resources through a set of simple APIs. Written
in Rust, this interface also exposes Python, C and Lua APIs for ease of
integration into nearly any computational environment.

The source code to build and deploy QRMI is available
`here <https://github.com/qiskit-community/qrmi>`__.


Workload Manager Agnostic
-------------------------

QRMI is workload manager agnostic, allowing it to integrate with a
range of workload managers. Full details about the plugin 
integrations are available in our :ref:`Quantum-HPC Integration paper <qrmi_integrations>`.
For more links and information about QRMI's integrations, see our :ref:`examples <examples_index>`.


Task Runner
-----------

An optional ``task_runner`` command line tool to execute quantum
payloads against quantum hardware is included in the Python package. For
more information, read the documentation available :ref:`here <task_runner>`.

------------

.. grid:: 1 1 2 3
   :gutter: 2
   :padding: 0
   :class-row: surface

   .. grid-item-card:: :octicon:`mortar-board` Getting Started
      :link: getting_started/INSTALLATION
      :link-type: doc

      The user documentation provides information on how to install and
      use QRMI.

   .. grid-item-card:: :octicon:`tools` Development
      :link: development/CONTRIBUTING
      :link-type: doc

      The developer documentation provides information on how to contribute
      to QRMI and how to run tests.

   .. grid-item-card:: :octicon:`file-code` Examples
      :link: examples/index
      :link-type: doc

      The examples provide information on how to use QRMI with different
      vendor frameworks.


Contributors
------------

.. container:: rounded-image

   .. contributors:: qiskit-community/qrmi
      :avatars:
      :exclude: dependabot[bot], pre-commit-ci[bot]


References and Acknowledgements
-------------------------------

.. toggle::

   #. Quantum SPANK plugins for Slurm https://github.com/qiskit-community/spank-plugins
   #. Slurm Documentation https://slurm.schedmd.com/
   #. Qiskit https://www.ibm.com/quantum/qiskit
   #. IBM Quantum https://www.ibm.com/quantum
   #. Pasqal https://pasqal.com
   #. STFC The Hartree Centre, https://www.hartree.stfc.ac.uk. This work was supported by the Hartree National Centre for Digital Innovation (HNCDI) programme.
   #. Rensselaer Polytechnic Institute, Center for Computational Innovation, https://cci.rpi.edu/
   #. Alice & Bob https://alice-bob.com/


.. toctree::
   :maxdepth: 2
   :caption: Getting Started
   :hidden:
   
   getting_started/INSTALLATION
   maestro-native-api
   getting_started/HELP_AND_SUPPORT

.. toctree::
   :maxdepth: 2
   :caption: Additional Resources
   :hidden:
   
   FAQ <additional_resources/FAQ>
   additional_resources/TROUBLESHOOTING
   migration/index
   additional_resources/CODE_OF_CONDUCT
   Citations <additional_resources/CITATION>

.. toctree::
   :maxdepth: 2
   :caption: Development
   :hidden:
   
   development/CONTRIBUTING
   development/TESTING
   development/DOCUMENTATION
   development/RELEASE_DEPLOYMENT
   Contributor Licensing Agreement <development/CLA>
   development/api_references/index

.. toctree::
   :maxdepth: 2
   :caption: Examples
   :hidden:
   
   examples/index
