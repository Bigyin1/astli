// Attributes belong to each named connection, even with a leading comma.
module crossings;
  link i_src ((* async *) .data_i(data_wide), (* async *) .data_2_i(b));
  link i_dst (
    // > CDC
     (* async *) .data_o(data_wide)
    ,(* async *) .data_2_o(b)
  );
  link i_mixed (
    .clock(clk),
    (* async *) .d_i(in),
    (* async *) (* keep *) .q_o(out)
  );

  // Skipping a connection leaves its separator in the list.
  link i_skip (
     .clk_i(clk)
    ,(* astli_fmt_skip *) .d_i(    data  )
    ,.q_o(q)
  );
  link i_optional (
    .clk_i(clk)
`ifdef DEBUG
    ,(* astli_fmt_skip *) .debug_o( dbg )
`endif
    ,.q_o(q)
  );
endmodule
