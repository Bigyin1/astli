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
endmodule
