"""Share the pypdf stream limits across local document workers."""


def configure_pypdf_stream_limits():
    """Set the supported pypdf stream-output and declared-length limits to 8 MiB.

    Returns:
        None; updates the local worker process configuration.

    Raises:
        ImportError: No compatible pypdf module is available.
    """
    maximum = 8 * 1024 * 1024
    try:
        from pypdf import overwrite_configuration
    except ImportError:
        # Older custom runtimes expose their supported limits on the filters module.
        import pypdf.filters as filters
        for name in (
            "JBIG2_MAX_OUTPUT_LENGTH", "LZW_MAX_OUTPUT_LENGTH",
            "MAX_ARRAY_BASED_STREAM_OUTPUT_LENGTH", "MAX_DECLARED_STREAM_LENGTH",
            "RUN_LENGTH_MAX_OUTPUT_LENGTH", "ZLIB_MAX_OUTPUT_LENGTH",
        ):
            if hasattr(filters, name):
                setattr(filters, name, maximum)
    else:
        overwrite_configuration(
            jbig2_maximum_output_length=maximum, lzw_maximum_output_length=maximum,
            array_based_stream_maximum_output_length=maximum, maximum_declared_stream_length=maximum,
            run_length_maximum_output_length=maximum, zlib_maximum_output_length=maximum,
            brotli_maximum_output_length=maximum,
        )
