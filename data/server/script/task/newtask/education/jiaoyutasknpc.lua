-- 新任务系统
-- BY:XIAOYANG(2004-11-29)

Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\master\\master_head.lua")
Include("\\script\\task\\newtask\\education_setnpcpos.lua")
-----------------------------------新手村武师-----------------------------
function education_wushi()
	Uworld1000 = nt_getTask(1000)      -- 新任务系统
	Uworld1065 = nt_getTask(1065)      -- 记录鲜肉数量的变量
	local name = GetName()  
	if ( Uworld1000 == 10 ) and ( Uworld1065 >= 3 ) then   
		Talk(1,"Uworld1000_end1",name.."<#>:  Sư phụ! Long thủ lĩnh bảo ta đến tìm ông. Đây là thịt tươi của ông.")
	elseif (( Uworld1000 == 20 ) or ( Uworld1000 == 30 )) then  
		Talk(1,"Uworld1000_end1",name.."<#>:  Sư phụ! Long thủ lĩnh bảo ta đến tìm ông. Đây là thịt tươi của ông.")
	elseif (( Uworld1000 == 10 ) or ( Uworld1000 == 20 ) or ( Uworld1000 == 30 )) and ( Uworld1065 < 3 ) then 
		Talk(1,"","A! Thịt tươi cũng không đủ! Bằng hữu! Ngươi không có thành ý chút nào. Hãy đi lấy 3 miếng thịt tươi về.")
	elseif ( Uworld1000 == 180 ) and ( Uworld1065 < 5 ) then
		Talk(1,"","Sao? Lại quên đưa thịt tươi cho ta, lấy đủ 5 miếng rồi quay lại.")
	elseif ( Uworld1000 == 180) or ( Uworld1000 == 190 ) then
		if ( Uworld1000 == 180 and Uworld1065 >= 5 ) then
			Uworld1065 = Uworld1065 - 5
			nt_setTask(1065,Uworld1065)
		elseif ( Uworld1000 == 180 ) then
			Talk(1,"no","Sao? Lại quên đưa thịt tươi cho ta, lấy đủ 5 miếng rồi quay lại.")
		end
			nt_setTask(1000,190) --环节10start
			Talk(10,"Uworld1000_good4",
			name.."<#>:  Sư phụ.","Ta không dám nhận, ta và ngươi không phân lớn nhỏ. Sao? Lại đem thịt tươi đến! Ha ha!",name.."<#>:  Long Ngũ thật sự khiến người tức giận.","ừ ừ! Thịt ngon! Thịt ngon.",name.."<#>:  Sư phụ! Con đang nói chuyện với người mà ","Ha ha...Long Đầu Nhi là người thẳng thắn, thật ra y vì tốt cho ngươi mà thôi. Không giáo huấn ngươi nghiêm khắc sau này ra giang hồ chết không kịp biết vì sao chết!",name.."<#>:  Nhưng mà ông ấy nói nặng quá.","Võ sư: Bạn trẻ, mọi chuyện nên nhịn, chỉ có quyết tâm luyện tập như kim cang bất hoại mới có thể làm nên đại sự.",name.."<#>:  A! Thì ra là thế.","Võ sư: ở trong thôn lâu rồi chắc ngươi cũng buồn. Có muốn kết giao vài vị bằng hữu không?",name.."<#>:  Muốn chứ!","Hãy ấn [F6] mở giao diện hảo hữu, ấn nút phía dưới để tìm kiếm, hoặc có thể chọn tên người chơi xung quanh... Hoặc có thể ấn [Ctrl] + chuột phải trên nguời của đối phương, chọn: hảo hữu")
	else 
		Talk(1,"","Nam bắc đều có những phong tục riêng, bạn phải học nhiều mới có thể tồn tại!")
	end
end

-----------------------------------杂货铺老板-----------------------------
function zboss()
	Uworld1000 = nt_getTask(1000)
	local name = GetName()  
		if ( Uworld1000 == 120 ) or ( Uworld1000 == 130 ) then
			nt_setTask(1000,130) --环节7start
			Describe(DescLink_ZaHuoPu.."<#>:  Bạn trẻ tìm ta có việc gì?<enter>"
			..name.."<#>:  Long thủ lĩnh bảo ta đến gặp ông.<enter>A! Tên chết tiệt đó lại sai ngươi đến phá ta! Ta không có gì để dạy ngươi cả!<enter>"
			..name.."<#>:  Sao lạ vậy? <enter> Mà này! Ngươi sau này hành tẩu giang hồ có thể sẽ nghe nói đến 'Thiên Hoàng Long Khí...<enter>"
			..name.."<#>:  Thiên Hoàng Long Khí?<enter> Đó là bộ áo giáp thần bí do Tần Thủy Hoàng chiêu tập thợ rèn giỏi của 7 nước làm nên. Nghe nói bên trong ẩn chứa bí mật rất lớn<enter>"
			..name.."<#>:  Hử?<enter> Cụ thể thì ta không rõ! à đúng rồi! Ta có Thổ Địa Phù, sau này khi ngươi luyện công mệt mỏi có thể sử dụng nó để lập tức quay về thành hoặc thôn!<enter>"
			..name.."<#>:  Có thứ này thật tốt! <enter> Tặng ngươi 2 tấm, nếu không tên chết tiệt kia lại nói ta ích kỷ! <enter>"
			..name.."<#>:  Ai? à! Long đầu lĩnh hả? <enter>Bạn trẻ hãy cố gắng nhé!",
			2,"Ta muốn xem bức họa đồ của Thiên Hoàng Long Khí /Uworld1000_tianhuanglongqi","Kết thúc đối thoại/Uworld1000_high7")
		else 
			Talk(1,"","Phiêu bạt giang hồ chẳng bằng ở nhà sống nhàn nhã thế này!")
		end
end

------------------------------------药铺老板----------------------------------
function yboss()
	Uworld1000 = nt_getTask(1000)
	local name = GetName()  
	if ( Uworld1000 == 80 ) or ( Uworld1000 == 90 ) then
		nt_setTask(1000,90) --环节5start
		Talk(9,"Uworld1000_high5","Khách quan cần gì?",name.."<#>:  Ta không có tiền, là Long thủ lĩnh bảo  ta đến tìm ông.","Ngũ Gia bảo ngươi đến à? Ta hiểu rồi! Thật ra ta cũng không có gì để dạy, trước tiên tặng ngươi 1 ít dược dược phẩm, có lúc hữu dụng",name.."<#>:  Cảm ơn.","Đừng khách sáo! Nên cố gắng! Biết đâu sau này ngươi sẽ trở thành một đại hiệp, có chỗ để ta nương nhờ'",name.."<#>:  Ông khách sáo rồi.","Sau này có thương tật, bệnh hoạn gì cứ đến tìm ta! Nếu muốn mua số lượng lớn có thể ấn phím [shift] và nhấn chuột phải",name.."<#>:  Được, ta biết rồi.","Ngươi hãy đi tìm thợ rèn đ ") 
	else 
		Talk(1,"","Lúc bị thương nhớ uống thuốc, phòng bệnh hơn chữa bệnh.")
	end
end

------------------------------------铁匠--------------------------------------
function tboss()
	Uworld1000 = nt_getTask(1000)
	local name = GetName() 
	 	if ( Uworld1000 == 100 ) or ( Uworld1000 == 110 ) then
			nt_setTask(1000,110) --环节6start
			Talk(11,"Uworld1000_high6"," A! Ngươi đến rồi!",name.."<#>:  Uhm! Chính tại hạ!","Muốn mua thứ gì?",name.."<#>:  Ta đến hỏi thăm tin tức.","Người của Ngũ Gia?",name.."<#>:  Đúng vậy.","Ta binh khí nào cũng có. Chiếu theo Ngũ hành mà chọn binh khí sẽ có thể kích hoạt các thuộc tính ẩn",name.."<#>:  Vậy sao!","Ngươi nhấn [I] để mở hành trang, tiếp theo nhấn [F3] để mở giao diện trang bị, ấn giữ chuột trái kéo thanh kiếm vào phần giao diện trang bị là có thể sử dụng",name.."<#>:  Cám ơn ông.","Đừng khách sáo! Bây giờ đi tìm chủ tạp hóa đi!")
		else
			Talk(1,"","Ngươi nên mua binh khí phòng thân.")
		end
end    

-----------------------------------城市铁匠-----------------------------------
function education_tiejiang()
	Uworld1000 = nt_getTask(1000)
	local name = GetName()  
	if ( Uworld1000 == 380 ) or ( Uworld1000 == 390 ) then
		nt_setTask(1000,390) --环节20start
		Talk(12,"Uworld1000_repair","Thần binh tái xuất, Thiên hạ sẽ càng hỗn loạn.Thời đại loạn lạc này bao giờ mới kết thúc đây.",name.."<#>:  Tiên sinh, ông nói gì vậy?","Là người của Ngũ Ca phái đến?",name.."<#>:  Đúng vậy.","Thiên Hoàng Long Khí đã tái xuất giang hồ, không biết sẽ đẫm máu bao lâu nữa.",name.."<#>:  'Thiên Hoàng Long Khí' là cái gì?","Sau này ngươi sẽ rõ. Ngũ Ca có để 1 bộ áo giáp ở đây, ngươi lấy đi.",name.."<#>:  Cám ơn ông.","Thứ này cất trong mật thất lâu ngày nên đã rỉ sét, lấy chút dầu lau nó đi.",name.."<#>:  Vậy làm thế nào?","Sau này nếu trang bị của ngươi bị hư, nhấn vào chữ sửa ở dưới giao diện trang bị, sau đó nhấp vào món đồ ngươi muốn sửa.",name.."<#>:  Vậy ta thử xem")
	elseif ( Uworld1000 == 400 ) or ( Uworld1000 == 410 ) then  --缺少对盔甲是否修理好的判断
		nt_setTask(1000,410) --环节21start
		Talk(9,"Uworld1000_luck1","Thợ rèn: Phào, đã sửa xong rồi.",name.."<#>:  Quả nhiên là khác hẳn!","Ngươi thấy thuộc tính ẩn trên trang bị đã kích hoạt chưa?",name.."<#>:  Thấy rồi, thấy rồi...Việc này là thế nào, ta không hiểu gì cả. Ta không tìm thấy trang bị kích hoạt.","Bởi vì ngũ hành của trang bị này tương sinh với ngũ hành của ngươi nên thuộc tính ẩn thứ nhất của trang bị sẽ tự động được kích hoạt. Kim sinh Thủy, Thủy sinh Mộc, Mộc sinh Hỏa, Hỏa sinh Thổ, Thổ sinh Kim.",name.."<#>:  Tốt quá! Ta đã hiểu rõ về Ngũ Hành rồi.","Bây giờ ta sẽ cho ngươi một món quà đặc biệt.",name.."<#>:      Là gì vậy?","Ta sẽ cho ngươi một trạng thái đặc biệt, mỗi giờ được 10 điểm may mắn.")
	else 
		Talk(1,"","Ngươi nên mua binh khí phòng thân.")
	end
end

function Uworld1000_repair() --增加双加过百衣一件
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 390 ) then
		local nItemIdx = 0;
		if ( GetSex() == 0 ) then --金
				if (GetSeries() == 0 ) then
					nItemIdx = AddItem(0,2,0,1,2,255,7);--水衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 1 ) then --木
					nItemIdx = AddItem(0,2,0,1,3,255,7);--火衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 2 ) then --水
					nItemIdx = AddItem(0,2,0,1,1,255,7);--木衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 3 ) then --火
					nItemIdx = AddItem(0,2,0,1,4,255,7);--土衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 4 ) then --土
					nItemIdx = AddItem(0,2,0,1,0,255,7);--金衣
					SetCurDurability(nItemIdx,14)
				end
			else 
				if (GetSeries() == 0 ) then --金
					nItemIdx = AddItem(0,2,9,1,2,255,7);--女水衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 1 ) then --木
					nItemIdx = AddItem(0,2,9,1,3,255,7);--女火衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 2 ) then --水
					nItemIdx = AddItem(0,2,9,1,1,255,7);--女木衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 3 ) then --火
					nItemIdx = AddItem(0,2,9,1,4,255,7);--女土衣
					SetCurDurability(nItemIdx,14)
				elseif (GetSeries() == 4 ) then --土
					nItemIdx = AddItem(0,2,9,1,0,255,7);--女金衣
					SetCurDurability(nItemIdx,14)
			end
		end
	end
	nt_setTask(1000,400) --环节20end
	Msg2Player("Thợ rèn đưa bạn áo giáp đã sửa xong.")	
end

function Uworld1000_luck1()
	local name = GetName()  
	Talk(4,"Uworld1000_luck2",name.."<#>:      Nghĩa là gì vậy?","May mắn là lúc ngươi đánh nhau với thú dữ sẽ có khả năng nhặt được trang bị tốt. Điểm may mắn cao nhất là 100. Hiện giờ ngươi được một giờ may mắn, hãy cố mà tận dụng.",name.."<#>:  Đa tạ, ta biết rồi."," Được rồi, hãy quay lại gặp người đã sai ngươi đến đây, hắn sẽ giao 1 bức thư của Ngũ Ca cho ngươi.")
end

function Uworld1000_luck2()
	local curCamp = nt_getCamp()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 410 ) then
	  	AddSkillState(441, 1, 1, 64800)        --增加幸运10一小时的判断
		AddOwnExp(2000)
	end
	nt_setTask(1000,420) --环节21end
	Msg2Player("Bạn nhận được 1 giờ may mắn có thể lấy nhặt được trang bị tốt.")
	if  ( curCamp == 0 ) then
		Msg2Player("Thợ rèn bảo bạn có thể về Phượng Tường tìm Ngạo Vân Tông.")
	elseif  ( curCamp == 2 ) then
		Msg2Player("Thợ rèn bảo bạn có thể đi Biện Kinh tìm Thác Bạt Hoài Xuyên.")
	elseif  ( curCamp == 1 )  then
		Msg2Player("Thợ rèn bảo bạn có thể đi Lâm An tìm Liễu Nam Vân.")
	end
end

----------------------------临安钱庄老板----------------------------------------

function education_qianzhuanglaoban()
	Uworld1000 = nt_getTask(1000)
	local name = GetName()  
	if ( Uworld1000 == 360 ) or ( Uworld1000 == 370 ) then
		nt_setTask(1000,370) --环节19start
		Talk(4,"Uworld1000_yinpiao","Ngươi là người của Ngũ Ca?",name.."<#>:  Đúng vậy."," Mời ngồi, năm xưa chịu ơn của Ngũ Ca, chuyện của ông ta cũng là chuyện của ta.",name.."<#>:  Thật ra Ngũ Gia bảo ta vào thành dạo.","Ta nói cho ngươi biết những chuyện cần lưu ý khi hành tẩu giang hồ.")
	end
end

---------------------------武林盟传人-----------------------------------------------
function education_wulinmengchuanren()
Uworld1000 = nt_getTask(1000)
	local name = GetName()  
	if ( Uworld1000 == 340 ) or ( Uworld1000 == 350 ) then 
		nt_setTask(1000,350) --环节18start
		Talk(8,"Uworld1000_goon3","Cuối cùng ngươi cũng đến rồi",name.."<#>:  Ông biết ta sẽ đến?","Tại hạ vốn có thể đoán được số mệnh, nhân duyên tài lộc...thì sao lại không biết!",name.."<#>:  Tiên sinh thật biết đùa.","Được rồi, ta sẽ cho ngươi biết một chút về phúc duyên. Phúc duyên là phương thức tích lũy 2 giờ chơi thì có thể đến 7 thành lớn hoặc Đào Hoa Nguyên tìm Võ Lâm Truyền Nhân nhận lãnh. Sau đó đến Tương Dương tìm Thần Bí Thương Nhân dùng điểm Phúc duyên đổi p",name.."<#> ồ! Có chuyện đó nữa sao! Phần thưởng có nhiều không?","Còn phải hỏi! Y rất giàu có, giang hồ hiếm có...",name.."<#>:  Vậy có hạn chế gì không?");
	end
end

function Uworld1000_tianhuanglongqi()
	Describe("<link=image:\\spr\\Ui3\\新任务系统\\任务图标\\tianhuanglongqi_01.spr>Thiên Hoàng Long Khí<link>",1,"Kết thúc/Uworld1000_high7")
end

function Uworld1000_high7()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 130 ) then
		if ( GetSex() == 0 ) then 
			AddItem(0,5,1,1,1,20)         --增加一双鞋子
		elseif ( GetSex() == 1 ) then 
			AddItem(0,5,3,1,1,20)
		end
		AddItem(5,0,0,0,0,0)         --增加两个回城符
		AddItem(5,0,0,0,0,0)
		AddOwnExp(200)
		nt_setTask(1000,140) --环节7end
		Msg2Player("Bạn nhận được 2 tấm Hồi Thành Phù.")
		Msg2Player("Bạn nhận được 1 đôi giày.")
		Msg2Player("Hãy quay về gặp Long Ngũ.")
		seteducationnpcpos()
	end
end

function Uworld1000_high5()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 90 ) then
		for i=1,3 do
			AddItem(1,0,0,2,0,0)                          --增加三瓶红药
		end
		AddOwnExp(200)
		nt_setTask(1000,100) --环节5end
		Msg2Player("Bạn nhận được 3 bình Hồng Dược Thủy.")
		Msg2Player("Hãy quay về đối thoại với thợ rèn.")
		seteducationnpcpos()
	end
end

function Uworld1000_high6()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 110 ) then
		AddOwnExp(200)
		nt_setTask(1000,120) --环节6end
		Msg2Player("Quay về đối thoại với Bà chủ tiệm tạp hóa.")
		seteducationnpcpos()
	end
end

function Uworld1000_end1()
	local name = GetName()  
	local Uworld1065 = nt_getTask(1065)
	local Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 10 ) then
		Uworld1065 = Uworld1065-3
		nt_setTask(1065,Uworld1065)
	end
	nt_setTask(1000,30) --环节2start
	Talk(5,"Uworld1000_wuxing","Lại là thịt tươi? Gần đây nhiều ngươi đến học võ vậy. Mệt chết đi được!",name.."<#>:  Nợ nước thù nhà, cần phải báo!","Thật không ngờ ngươi lại có chí khí như vậy. Ta dạy ngươi bài học đầu tiên: ấn phím [V] là có thể ngồi xuống hồi phục khí huyết. Sau này khi phiêu bạt giang hồ, hãy dùng cách này để lấy lại chút hơi sức giữ được mạng sống",name.."<#>:  Đa tạ sư phụ!","Âm Dương tương sinh, Ngũ Hành tương khắc. Bây giờ ta sẽ dạy ngươi 1 bộ Ngũ Hành quyền pháp.")
end

function Uworld1000_wuxing()
Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 30 ) then
		AddOwnExp(350)	
		if ( GetSeries() == 0 ) then
			AddMagic(445)   --金
		elseif ( GetSeries() == 1 ) then
			AddMagic(446) 	--木
		elseif ( GetSeries() == 2 ) then	
			AddMagic(447) 	--水
		elseif ( GetSeries() == 3 ) then
			AddMagic(448) 	--火
		elseif ( GetSeries() == 4 ) then
			AddMagic(449) 	--土
		end
	end
		nt_setTask(1000,40) --环节2end
		seteducationnpcpos()
		Msg2Player("Bạn học được Ngũ Hành quyền pháp.")
		Talk(2,"","Bộ võ công này chỉ để hộ thân, luyện tập rất chậm! Chỉ cần ngươi hiểu được nguyên lý 'Sinh khắc' thì hiệu quả khắc chế kẻ địch sẽ tăng gấp bội: Kim khắc Mộc, Mộc khắc Thổ, Thổ khắc Thủy, Thủy khắc Hỏa, Hỏa khắc Kim","Võ học lấy chuyên cần luyện tập là chính... Ai da! Miệng lại khát rồi! Thôi ngươi hãy quay về tìm Long Đầu đi!")
end

function Uworld1000_good4()
	local name = GetName()  
	Talk(9,"Uworld1000_changewuxing",name.."<#>:  ồ, hóa ra lại tiện lợi như vậy.","Ngươi có thể thử xem rồi hãy đến tìm ta.",name.."<#>:  Ta đã thử xong.","Nếu ngươi muốn tiến thêm một bước, cùng bạn bè kết thành huynh đệ chi giao thì có thể đến Nam Nhạc trấn tự miếu, tìm Tĩnh Đốc thiền sư!",name.."<#> Được! Ta nhớ rồi","Trên nẻo đường bôn tẩu Giang hồ, có nhiều bằng hữu tức là có nhiều sự trợ giúp","Được rồi, ta tặng ngươi 1 bảo kiếm có thuộc tính ẩn! và có 1 sợi dây chuyền có thuộc tính, trang bị chúng, ngươi sẽ thấy được hiệu nghiệm của Ngũ Hành: thuộc tính ẩn trên kiếm của ngươi sẽ được kích hoạt",name.."<#>:  Quả nhiên là huyền diệu!","Sau này muốn kích hoạt trang bị, ấn [I], thấy ở dưới xem ở dưới dòng màu vàng của dòng trang bị sẽ biết thuộc tính của trang bị. Bây giờ ngươi về đi, có gì không hiểu ấn [F1] ra xem, về phương diện nhiệm vụ thì nhấn [F11]")
end

function Uworld1000_changewuxing()
	local name = GetName()  
	Talk(2,"Uworld1000_high9","Võ công lần trước dạy ngươi chỉ thử xem sự nhẫn nại của ngươi. Bây giờ ta sẽ dạy ngươi võ công chính tông","Chỉ cần dựa theo bộ võ công này, chăm chỉ luyện tập. Ngày trở thành cao thủ sẽ không còn xa.")
end

function Uworld1000_high9()
	Uworld1000 = nt_getTask(1000)
	local Uworld1067 = nt_getTask(1067)
	local Uworld445 = HaveMagic(445)
	local Uworld446 = HaveMagic(446)
	local Uworld447 = HaveMagic(447)
	local Uworld448 = HaveMagic(448)
	local Uworld449 = HaveMagic(449)
	if ( Uworld1000 == 190 ) then
		if ( GetSex() == 0 ) then 
			if ( GetSeries() == 0 ) then--金
				AddVerItem(4,3,0,0,0,1,3,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,1,1,1,60,2,2,0,0,0,0) --项链  
			elseif ( GetSeries() == 1 ) then--木
				AddVerItem(4,3,0,0,0,1,2,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,1,1,0,60,2,2,0,0,0,0) --项链  
			elseif ( GetSeries() == 2 ) then--水	
				AddVerItem(4,3,0,0,0,1,4,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,1,1,3,60,2,2,0,0,0,0) --项链  
			elseif ( GetSeries() == 3 ) then--火
				AddVerItem(4,3,0,0,0,1,1,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,1,1,2,60,2,2,0,0,0,0) --项链  
			elseif ( GetSeries() == 4 ) then--土
				AddVerItem(4,3,0,0,0,1,1,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,1,1,2,60,2,2,0,0,0,0) --项链  
			end
		else 
			if ( GetSeries() == 0 ) then--金
				AddVerItem(4,3,0,0,0,1,3,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,0,1,1,60,2,2,0,0,0,0) --项链  		
			elseif ( GetSeries() == 1 ) then--木
				AddVerItem(4,3,0,0,0,1,2,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,0,1,0,60,2,2,0,0,0,0) --项链  
			elseif ( GetSeries() == 2 ) then--水	
				AddVerItem(4,3,0,0,0,1,4,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,0,1,3,60,2,2,0,0,0,0) --项链  
			elseif ( GetSeries() == 3 ) then--火
				AddVerItem(4,3,0,0,0,1,1,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,0,1,2,60,2,2,0,0,0,0) --项链  
			elseif ( GetSeries() == 4 ) then--土
				AddVerItem(4,3,0,0,0,1,1,50,1,2,0,0,0,0) --剑    
				AddItem(0,4,0,1,2,60,2,2,0,0,0,0) --项链  
			end
		end
	end
	if (( Uworld445 ~= -1 ) or ( Uworld446 ~= -1 ) or ( Uworld447 ~= -1 ) or ( Uworld448 ~= -1 ) or ( Uworld449 ~= -1 )) and ( Uworld1067 <  10 ) then
		if ( Uworld445 ~= -1 ) then
			DelMagic(445)
			AddMagic(534,1)
			AddMagicPoint(Uworld445)
		elseif ( Uworld446 ~= -1 ) then
			DelMagic(446)
			AddMagic(535,1)
			AddMagicPoint(Uworld446)
		elseif ( Uworld447 ~= -1 ) then
			DelMagic(447)
			AddMagic(536,1)
			AddMagicPoint(Uworld447)
		elseif ( Uworld448 ~= -1 ) then
			DelMagic(448)
			AddMagic(537,1)
			AddMagicPoint(Uworld448)
		elseif ( Uworld449 ~= -1 ) then
			DelMagic(449)
			AddMagic(538,1)
			AddMagicPoint(Uworld449)
		end
		nt_setTask(1067,10)
	end
	AddOwnExp(800)
	nt_setTask(1000,200) 
	Msg2Player("Võ sư hướng dẫn bạn cách tìm hảo hữu, có thể nhấn F1 mở Cẩm nang ra xem. Bạn có thể quay về gặp Long Ngũ.")
	Msg2Player("Bạn nhận được 1 thanh Bảo kiếm và sợi dây chuyền, có thể dùng dây chuyền kích hoạt kiếm.")
	Msg2Player("Bạn đã học được kỹ năng công kích Ngũ hành.")
	seteducationnpcpos()
end

function Uworld1000_yinpiao()
	local name = GetName()  
	Talk(1,"Uworld1000_get","Ngân phiếu cũng tương đương với Nguyên bảo, có thể đổi ra giờ chơi hoặc tiền Đồng. Ngươi hãy đi tìm thợ rèn để hỏi thêm")
end

function Uworld1000_get()
	AddOwnExp(5000)
	nt_setTask(1000,380)	--环节19end
	Msg2Player("Chủ tiền trang bảo bạn đến tìm Thợ rèn trong thành")	
	seteducationnpcpos()
end


function Uworld1000_goon3()
	local name = GetName()  
	Talk(3,"Uworld1000_queding","Có chứ, nạp thẻ mới có thể lãnh quà!",name.."<#>:  Ta hiểu rồi!","Ngươi tư chất thông minh, giờ hãy đến Lâm An tìm Chủ tiền trang (180, 191) ,Ông ta sẽ chỉ điểm cho ngươi.Tìm Xa phu trong thành đưa ngươi đi.")
end

function Uworld1000_queding()
	AddOwnExp(5000)
	nt_setTask(1000,360) --环节18end 
	Msg2Player("Võ Lâm Truyền Nhân bảo bạn tìm Chủ tiền trang Lâm An.")	
	seteducationnpcpos()
end

function no()
end